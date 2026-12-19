mod body;
#[cfg(test)]
pub(crate) mod fixture;
mod head;
mod package;
mod switch;

use std::collections::HashMap;

use crate::budget::Budget;
use crate::budget::MAP_ENTRY;
use crate::chart;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::source::BinItem;
use crate::source::Document;
use crate::source::MasterPage;
use crate::source::ole_references;
use crate::xml::Tree;
use crate::zip::Archive;

const BIN_DATA: &str = "bindata/";
const CHART_FOLDER: &str = "chart/";
const STORAGE_EXTENSION: &str = ".ole";
const KEEP_BLANK: [&str; 4] = ["t", "script", "stringParam", "text"];

/// Reads an HWPX package into the source model, charging what it builds to `budget`.
pub(crate) fn read(bytes: &[u8], limits: &Limits, budget: &mut Budget) -> Result<Document, Error> {
    let mut archive = Archive::open(bytes, limits, budget)?;
    let package = package::read(&mut archive, limits, budget)?;
    let mut document = Document::default();
    let header = archive.read(&package.header)?.ok_or_else(|| {
        Error::new(
            ErrorKind::NotHwp,
            "the ZIP archive has no HWPX header, so it is not an HWPX document",
        )
    })?;
    let tree = Tree::parse(&header, limits.max_depth, budget, &KEEP_BLANK)?;
    drop(header);
    let refs = head::read(&tree, &mut document, budget);
    drop(tree);
    budget.check()?;
    let mut bins: HashMap<String, usize> = HashMap::new();
    for item in &package.items {
        if item.href.to_ascii_lowercase().starts_with(BIN_DATA) {
            let heap = item.id.len().saturating_add(item.href.len());
            if !budget.node::<BinItem>(heap) || !budget.bytes(2 * MAP_ENTRY + item.id.len()) {
                break;
            }
            bins.entry(item.id.clone())
                .or_insert(document.bin_items.len());
            let storage = item.href.to_ascii_lowercase().ends_with(STORAGE_EXTENSION);
            document.bin_items.push(if storage {
                BinItem::Storage {
                    path: item.href.clone(),
                    chart: None,
                }
            } else if item.embedded {
                BinItem::Embedded {
                    path: item.href.clone(),
                }
            } else {
                BinItem::Link {
                    path: item.href.clone(),
                }
            });
        }
    }
    budget.check()?;
    let charts = read_charts(&mut archive, &mut document, limits, budget)?;
    let mut masters: HashMap<String, Option<usize>> = HashMap::new();
    let mut hrefs: HashMap<&str, &str> = HashMap::new();
    for item in &package.items {
        if !budget.bytes(MAP_ENTRY) {
            break;
        }
        hrefs.entry(item.id.as_str()).or_insert(item.href.as_str());
    }
    for name in &package.sections {
        let Some(data) = archive.read(name)? else {
            continue;
        };
        let tree = Tree::parse(&data, limits.max_depth, budget, &KEEP_BLANK)?;
        drop(data);
        let (mut section, master_refs) =
            body::read_section(&tree, &refs, &bins, &charts, limits.max_depth, budget);
        drop(tree);
        for id in master_refs {
            if !masters.contains_key(&id) {
                let href = hrefs.get(id.as_str()).copied();
                let master =
                    read_master(&mut archive, href, &refs, &bins, &charts, limits, budget)?;
                if !budget.bytes(MAP_ENTRY.saturating_add(id.len())) {
                    break;
                }
                let index = master.map(|master| {
                    document.master_pages.push(master);
                    document.master_pages.len() - 1
                });
                masters.insert(id.clone(), index);
            }
            if let Some(Some(index)) = masters.get(&id)
                && budget.bytes(size_of::<usize>())
            {
                section.master_pages.push(*index);
            }
        }
        budget.check()?;
        document.sections.push(section);
    }
    if document.sections.is_empty() {
        return Err(Error::new(
            ErrorKind::NotHwp,
            "the ZIP archive has no HWPX section, so it is not an HWPX document",
        ));
    }
    read_storage_charts(&mut archive, &mut document, limits, budget)?;
    Ok(document)
}

fn read_master(
    archive: &mut Archive<'_>,
    href: Option<&str>,
    refs: &head::Refs,
    bins: &HashMap<String, usize>,
    charts: &HashMap<String, usize>,
    limits: &Limits,
    budget: &mut Budget,
) -> Result<Option<MasterPage>, Error> {
    let Some(data) = href.map(|href| archive.read(href)).transpose()?.flatten() else {
        return Ok(None);
    };
    let tree = Tree::parse(&data, limits.max_depth, budget, &KEEP_BLANK)?;
    drop(data);
    Ok(body::read_master_page(
        &tree,
        refs,
        bins,
        charts,
        limits.max_depth,
        budget,
    ))
}

fn read_charts(
    archive: &mut Archive<'_>,
    document: &mut Document,
    limits: &Limits,
    budget: &mut Budget,
) -> Result<HashMap<String, usize>, Error> {
    let names: Vec<String> = archive
        .names()
        .filter(|name| is_chart_part(name))
        .map(str::to_string)
        .collect();
    let mut charts = HashMap::new();
    for name in names {
        let data = match archive.read(&name) {
            Ok(Some(data)) => data,
            Ok(None) => continue,
            Err(error) if error.kind() == ErrorKind::LimitExceeded => return Err(error),
            Err(_) => continue,
        };
        let read = chart::read(&data, limits.max_depth, budget);
        budget.check()?;
        if let Some(read) = read
            && budget.bytes(2 * MAP_ENTRY + name.len())
        {
            charts.insert(crate::zip::key(&name), document.charts.len());
            document.charts.push(read);
        }
    }
    budget.check()?;
    Ok(charts)
}

fn read_storage_charts(
    archive: &mut Archive<'_>,
    document: &mut Document,
    limits: &Limits,
    budget: &mut Budget,
) -> Result<(), Error> {
    let max_bytes = usize::try_from(limits.max_stream_bytes).unwrap_or(usize::MAX);
    let used = ole_references(&document.sections, document.bin_items.len());
    for (item, used) in document.bin_items.iter_mut().zip(used) {
        let BinItem::Storage { path, chart } = item else {
            continue;
        };
        let Some(data) = used.then(|| archive.read(path).ok().flatten()).flatten() else {
            continue;
        };
        let read = chart::from_storage(&data, max_bytes, limits.max_depth, budget);
        drop(data);
        budget.check()?;
        if let Some(read) = read {
            *chart = Some(document.charts.len());
            document.charts.push(read);
        }
    }
    Ok(())
}

fn is_chart_part(name: &str) -> bool {
    let key = crate::zip::key(name);
    key.starts_with(CHART_FOLDER) && key.ends_with(".xml")
}

#[cfg(test)]
#[path = "hwpx/hostile.test.rs"]
mod hostile;

#[cfg(test)]
#[path = "hwpx.test.rs"]
mod tests;

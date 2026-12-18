mod body;
#[cfg(test)]
pub(crate) mod fixture;
mod head;
mod package;
mod switch;

use std::collections::HashMap;

use crate::budget::Budget;
use crate::budget::MAP_ENTRY;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::source::BinItem;
use crate::source::Document;
use crate::xml::Tree;
use crate::zip::Archive;

const BIN_DATA: &str = "bindata/";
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
            document.bin_items.push(if item.embedded {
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
    for name in &package.sections {
        let Some(data) = archive.read(name)? else {
            continue;
        };
        let tree = Tree::parse(&data, limits.max_depth, budget, &KEEP_BLANK)?;
        drop(data);
        let section = body::read_section(&tree, &refs, &bins, limits.max_depth, budget);
        drop(tree);
        budget.check()?;
        document.sections.push(section);
    }
    if document.sections.is_empty() {
        return Err(Error::new(
            ErrorKind::NotHwp,
            "the ZIP archive has no HWPX section, so it is not an HWPX document",
        ));
    }
    Ok(document)
}

#[cfg(test)]
#[path = "hwpx/hostile.test.rs"]
mod hostile;

#[cfg(test)]
#[path = "hwpx.test.rs"]
mod tests;

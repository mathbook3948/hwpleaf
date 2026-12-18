use std::collections::HashMap;
use std::collections::HashSet;

use crate::budget::Budget;
use crate::budget::MAP_ENTRY;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::xml::Ns;
use crate::xml::Tree;
use crate::zip::Archive;

const CONTAINER: &str = "META-INF/container.xml";
const DEFAULT_PACKAGE: &str = "Contents/content.hpf";
const DEFAULT_HEADER: &str = "Contents/header.xml";
const MANIFEST: &str = "META-INF/manifest.xml";
const ENCRYPTION: &[u8] = b"encryption-data";
const PACKAGE_TYPE: &str = "application/hwpml-package+xml";
const MAX_SECTIONS: usize = 65536;

/// One file the package lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) id: String,
    pub(crate) href: String,
    pub(crate) embedded: bool,
}

/// What the package says about where the parts of the document are.
#[derive(Debug, Default)]
pub(crate) struct Package {
    pub(crate) header: String,
    pub(crate) sections: Vec<String>,
    pub(crate) items: Vec<Item>,
}

/// Reads the container and the OPF package of the archive, and checks the archive is not
/// encrypted.
pub(crate) fn read(
    archive: &mut Archive<'_>,
    limits: &Limits,
    budget: &mut Budget,
) -> Result<Package, Error> {
    if let Some(manifest) = archive.read(MANIFEST)?
        && manifest
            .windows(ENCRYPTION.len())
            .any(|window| window == ENCRYPTION)
    {
        return Err(Error::new(
            ErrorKind::Unsupported,
            "the document is encrypted, and hwpleaf reads no encrypted HWPX packages",
        ));
    }
    let located = package_path(archive, limits, budget)?;
    let path = located.unwrap_or_else(|| DEFAULT_PACKAGE.to_string());
    let (items, spine) = read_opf(archive, limits, budget, &path)?;
    budget.check()?;
    let mut package = Package {
        items,
        ..Package::default()
    };
    package.header = package
        .items
        .iter()
        .find(|item| {
            item.id == "header" || file_name(&item.href).eq_ignore_ascii_case("header.xml")
        })
        .map_or_else(|| DEFAULT_HEADER.to_string(), |item| item.href.clone());
    budget.bytes(package.items.len().saturating_mul(2 * MAP_ENTRY));
    budget.check()?;
    package.sections = section_order(&package.items, &spine);
    for section in &package.sections {
        budget.node::<String>(section.len());
    }
    budget.check()?;
    if package.sections.is_empty() {
        package.sections = fallback_sections(archive, budget);
    }
    budget.check()?;
    Ok(package)
}

fn read_opf(
    archive: &mut Archive<'_>,
    limits: &Limits,
    budget: &mut Budget,
    path: &str,
) -> Result<(Vec<Item>, Vec<String>), Error> {
    let mut items: Vec<Item> = Vec::new();
    let mut spine: Vec<String> = Vec::new();
    let Some(bytes) = archive.read(path)? else {
        return Ok((items, spine));
    };
    let tree = Tree::parse(&bytes, limits.max_depth, budget, &[])?;
    let base = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let Some(root) = tree.root() else {
        return Ok((items, spine));
    };
    for part in root.elements() {
        crate::work::add(1);
        match part.name() {
            "manifest" if part.ns() == Ns::Opf => {
                for item in part.elements().filter(|e| e.is(Ns::Opf, "item")) {
                    crate::work::add(1);
                    let id = item.attribute("id").unwrap_or_default().to_string();
                    let href = resolve(archive, base, item.attribute("href").unwrap_or_default());
                    if !budget.node::<Item>(id.len() + href.len()) {
                        break;
                    }
                    items.push(Item {
                        id,
                        href,
                        embedded: item.attribute("isEmbeded") != Some("0"),
                    });
                }
            }
            "spine" if part.ns() == Ns::Opf => {
                for item in part.elements().filter(|e| e.is(Ns::Opf, "itemref")) {
                    crate::work::add(1);
                    let idref = item.attribute("idref").unwrap_or_default().to_string();
                    if !budget.node::<String>(idref.len()) {
                        break;
                    }
                    spine.push(idref);
                }
            }
            _ => {}
        }
    }
    Ok((items, spine))
}

fn section_order(items: &[Item], spine: &[String]) -> Vec<String> {
    let mut by_id: HashMap<&str, &Item> = HashMap::new();
    for item in items {
        by_id.entry(item.id.as_str()).or_insert(item);
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut sections: Vec<String> = Vec::new();
    for id in spine {
        if let Some(item) = by_id.get(id.as_str())
            && is_section(&item.href)
            && sections.len() < MAX_SECTIONS
            && seen.insert(crate::zip::key(&item.href))
        {
            sections.push(item.href.clone());
        }
    }
    if sections.is_empty() {
        for item in items {
            if is_section(&item.href) && seen.insert(crate::zip::key(&item.href)) {
                sections.push(item.href.clone());
            }
        }
        sections.sort_by_key(|href| section_number(href));
        sections.truncate(MAX_SECTIONS);
    }
    sections
}

fn fallback_sections(archive: &Archive<'_>, budget: &mut Budget) -> Vec<String> {
    let mut sections = Vec::new();
    let mut index = 0usize;
    loop {
        let name = format!("Contents/section{index}.xml");
        if !archive.contains(&name) || index >= MAX_SECTIONS {
            break;
        }
        if !budget.node::<String>(name.len()) {
            break;
        }
        sections.push(name);
        index = index.saturating_add(1);
    }
    sections
}

fn package_path(
    archive: &mut Archive<'_>,
    limits: &Limits,
    budget: &mut Budget,
) -> Result<Option<String>, Error> {
    let Some(bytes) = archive.read(CONTAINER)? else {
        return Ok(None);
    };
    let tree = Tree::parse(&bytes, limits.max_depth, budget, &[])?;
    let Some(root) = tree.root() else {
        return Ok(None);
    };
    for list in root.elements().filter(|e| e.is(Ns::Container, "rootfiles")) {
        for file in list.elements().filter(|e| e.is(Ns::Container, "rootfile")) {
            crate::work::add(1);
            let kind = file.attribute("media-type").unwrap_or_default();
            if kind == PACKAGE_TYPE
                && let Some(path) = file.attribute("full-path")
            {
                return Ok(Some(path.trim_start_matches('/').to_string()));
            }
        }
    }
    Ok(None)
}

fn resolve(archive: &Archive<'_>, base: &str, href: &str) -> String {
    let href = href.trim_start_matches('/');
    if base.is_empty() || archive.contains(href) {
        return href.to_string();
    }
    let relative = format!("{base}/{href}");
    if archive.contains(&relative) {
        relative
    } else {
        href.to_string()
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_section(href: &str) -> bool {
    let name = file_name(href).to_ascii_lowercase();
    name.strip_prefix("section")
        .and_then(|rest| rest.strip_suffix(".xml"))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

fn section_number(href: &str) -> u64 {
    file_name(href)
        .to_ascii_lowercase()
        .trim_start_matches("section")
        .trim_end_matches(".xml")
        .parse()
        .unwrap_or(u64::MAX)
}

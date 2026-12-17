use std::collections::HashMap;
use std::collections::HashSet;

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
    records: &mut u64,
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
    let located = package_path(archive, limits, records)?;
    let mut package = Package::default();
    let mut spine: Vec<String> = Vec::new();
    let path = located.unwrap_or_else(|| DEFAULT_PACKAGE.to_string());
    if let Some(bytes) = archive.read(&path)? {
        let tree = Tree::parse(&bytes, limits.max_depth, records, &[])?;
        let base = path.rsplit_once('/').map_or("", |(dir, _)| dir).to_string();
        if let Some(root) = tree.root() {
            for part in root.elements() {
                crate::work::add(1);
                match part.name() {
                    "manifest" if part.ns() == Ns::Opf => {
                        for item in part.elements().filter(|e| e.is(Ns::Opf, "item")) {
                            crate::work::add(1);
                            package.items.push(Item {
                                id: item.attribute("id").unwrap_or_default().to_string(),
                                href: resolve(
                                    archive,
                                    &base,
                                    item.attribute("href").unwrap_or_default(),
                                ),
                                embedded: item.attribute("isEmbeded") != Some("0"),
                            });
                        }
                    }
                    "spine" if part.ns() == Ns::Opf => {
                        for item in part.elements().filter(|e| e.is(Ns::Opf, "itemref")) {
                            crate::work::add(1);
                            spine.push(item.attribute("idref").unwrap_or_default().to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    package.header = package
        .items
        .iter()
        .find(|item| {
            item.id == "header" || file_name(&item.href).eq_ignore_ascii_case("header.xml")
        })
        .map_or_else(|| DEFAULT_HEADER.to_string(), |item| item.href.clone());
    let mut by_id: HashMap<&str, &Item> = HashMap::new();
    for item in &package.items {
        by_id.entry(item.id.as_str()).or_insert(item);
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut sections: Vec<String> = Vec::new();
    for id in &spine {
        if let Some(item) = by_id.get(id.as_str())
            && is_section(&item.href)
            && sections.len() < MAX_SECTIONS
            && seen.insert(item.href.as_str())
        {
            sections.push(item.href.clone());
        }
    }
    if sections.is_empty() {
        for item in &package.items {
            if is_section(&item.href) && seen.insert(item.href.as_str()) {
                sections.push(item.href.clone());
            }
        }
        sections.sort_by_key(|href| section_number(href));
        sections.truncate(MAX_SECTIONS);
    }
    package.sections = sections;
    if package.sections.is_empty() {
        let mut index = 0usize;
        loop {
            let name = format!("Contents/section{index}.xml");
            if !archive.contains(&name) || index >= MAX_SECTIONS {
                break;
            }
            package.sections.push(name);
            index = index.saturating_add(1);
        }
    }
    Ok(package)
}

fn package_path(
    archive: &mut Archive<'_>,
    limits: &Limits,
    records: &mut u64,
) -> Result<Option<String>, Error> {
    let Some(bytes) = archive.read(CONTAINER)? else {
        return Ok(None);
    };
    let tree = Tree::parse(&bytes, limits.max_depth, records, &[])?;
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

mod body;
#[cfg(test)]
pub(crate) mod fixture;
mod head;
mod package;
mod switch;

use std::collections::HashMap;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::source::BinItem;
use crate::source::Document;
use crate::xml::Tree;
use crate::zip::Archive;

const BIN_DATA: &str = "bindata/";
const KEEP_BLANK: [&str; 4] = ["t", "script", "stringParam", "text"];

/// Reads an HWPX package into the source model.
pub(crate) fn read(bytes: &[u8], limits: &Limits) -> Result<Document, Error> {
    let mut records = limits.max_records;
    let mut archive = Archive::open(bytes, limits, &mut records)?;
    let package = package::read(&mut archive, limits, &mut records)?;
    let mut document = Document::default();
    let header = archive.read(&package.header)?.ok_or_else(|| {
        Error::new(
            ErrorKind::NotHwp,
            "the ZIP archive has no HWPX header, so it is not an HWPX document",
        )
    })?;
    let tree = Tree::parse(&header, limits.max_depth, &mut records, &KEEP_BLANK)?;
    drop(header);
    let refs = head::read(&tree, &mut document);
    drop(tree);
    let mut bins: HashMap<String, usize> = HashMap::new();
    for item in &package.items {
        if item.href.to_ascii_lowercase().starts_with(BIN_DATA) {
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
    for name in &package.sections {
        let Some(data) = archive.read(name)? else {
            continue;
        };
        let tree = Tree::parse(&data, limits.max_depth, &mut records, &KEEP_BLANK)?;
        drop(data);
        document
            .sections
            .push(body::read_section(&tree, &refs, &bins, limits.max_depth));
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

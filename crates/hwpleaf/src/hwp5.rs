mod body;
mod doc_info;
mod header;
mod records;
mod stream;

use crate::budget::Budget;
use crate::cfb::Compound;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::source::Document;

use self::stream::Streams;

/// Reads an HWP 5.0 compound file into the source model, charging what it builds to `budget`.
pub(crate) fn read(bytes: &[u8], limits: &Limits, budget: &mut Budget) -> Result<Document, Error> {
    let compound = Compound::open(bytes).ok_or_else(|| {
        Error::new(
            ErrorKind::Damaged,
            "the compound file of the document is damaged",
        )
    })?;
    let mut streams = Streams::new(compound, limits);
    let header = header::read(&mut streams)?;
    streams.set_compressed(header.compressed);
    let info = streams
        .read(&["DocInfo"])?
        .ok_or_else(|| Error::new(ErrorKind::Damaged, "the document has no DocInfo stream"))?;
    let mut document = doc_info::read(&info, budget);
    drop(info);
    budget.check()?;
    let mut index = 0usize;
    loop {
        let name = format!("Section{index}");
        let Some(data) = streams.read(&["BodyText", &name])? else {
            break;
        };
        let section = body::read_section(&data, limits.max_depth, budget);
        budget.check()?;
        document.sections.push(section);
        index = index.saturating_add(1);
    }
    if document.sections.is_empty() {
        return Err(Error::new(
            ErrorKind::Damaged,
            "the document has no BodyText stream",
        ));
    }
    Ok(document)
}

#[cfg(test)]
#[path = "hwp5.test.rs"]
mod tests;

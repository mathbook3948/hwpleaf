mod body;
mod distribution;
mod doc_info;
mod form;
mod header;
mod records;
mod stream;

use crate::budget::Budget;
use crate::cfb::Compound;
use crate::chart;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::source::BinItem;
use crate::source::Document;
use crate::source::Memo;
use crate::source::ole_references;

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
    streams.set_distribution(header.distribution);
    let info = streams
        .read(&["DocInfo"])?
        .ok_or_else(|| Error::new(ErrorKind::Damaged, "the document has no DocInfo stream"))?;
    let mut document = doc_info::read(&info, budget);
    drop(info);
    budget.check()?;
    let mut index = 0usize;
    while let Some(data) = streams.read_section(index)? {
        let (mut section, memos, master_pages) =
            body::read_section(&data, limits.max_depth, budget);
        for master in master_pages {
            if budget.bytes(size_of::<usize>()) {
                section.master_pages.push(document.master_pages.len());
                document.master_pages.push(master);
            }
        }
        budget.check()?;
        document.memos.extend(memos.into_iter().map(|memo| Memo {
            section: document.sections.len(),
            ..memo
        }));
        document.sections.push(section);
        index = index.saturating_add(1);
    }
    if document.sections.is_empty() {
        let message = if header.distribution {
            "the distribution document has no ViewText section stream"
        } else {
            "the document has no BodyText section stream"
        };
        return Err(Error::new(ErrorKind::Damaged, message));
    }
    read_charts(&mut streams, &mut document, limits, budget)?;
    Ok(document)
}

fn read_charts(
    streams: &mut Streams<'_>,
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
        if !used {
            continue;
        }
        let parts: Vec<&str> = path.split('/').collect();
        let Some(data) = streams.read_storage(&parts).ok().flatten() else {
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

#[cfg(test)]
#[path = "hwp5.test.rs"]
mod tests;

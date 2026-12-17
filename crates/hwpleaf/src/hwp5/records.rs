use crate::error::Error;
use crate::error::ErrorKind;

const SIZE_ESCAPE: u32 = 0xFFF;

/// One record: its tag, its nesting level, and its bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Record<'a> {
    /// The tag that says what the record holds.
    pub(crate) tag: u16,
    /// The nesting level, 0 for the top.
    pub(crate) level: u16,
    /// The bytes after the header.
    pub(crate) data: &'a [u8],
}

/// The records of one stream, with where each one's descendants end.
#[derive(Debug, Default)]
pub(crate) struct Records<'a> {
    items: Vec<Record<'a>>,
    ends: Vec<usize>,
}

impl<'a> Records<'a> {
    /// Reads every record of `bytes`, stopping at the first one that does not fit in the bytes
    /// left, and counting each against `budget`, the number of records still allowed.
    pub(crate) fn parse(bytes: &'a [u8], budget: &mut u64) -> Result<Self, Error> {
        let mut items = Vec::new();
        let mut at = 0usize;
        while at < bytes.len() {
            let Some(header) = word(bytes, at) else {
                break;
            };
            let mut start = at.saturating_add(4);
            let mut size = usize::try_from(header >> 20).unwrap_or(usize::MAX);
            if header >> 20 == SIZE_ESCAPE {
                let Some(long) = word(bytes, start) else {
                    break;
                };
                size = usize::try_from(long).unwrap_or(usize::MAX);
                start = start.saturating_add(4);
            }
            let Some(data) = start
                .checked_add(size)
                .and_then(|end| bytes.get(start..end))
            else {
                break;
            };
            *budget = budget.checked_sub(1).ok_or_else(|| {
                Error::new(
                    ErrorKind::LimitExceeded,
                    "the document holds too many records",
                )
            })?;
            crate::work::add(1);
            items.push(Record {
                tag: u16::try_from(header & 0x3FF).unwrap_or(0),
                level: u16::try_from((header >> 10) & 0x3FF).unwrap_or(0),
                data,
            });
            at = start.saturating_add(size);
        }
        let ends = ends_of(&items);
        Ok(Self { items, ends })
    }

    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    pub(crate) fn get(&self, index: usize) -> Option<&Record<'a>> {
        self.items.get(index)
    }

    /// The index after the record at `index` and all its descendants.
    pub(crate) fn end(&self, index: usize) -> usize {
        self.ends.get(index).copied().unwrap_or(self.items.len())
    }

    /// The indices of the direct children of the record at `index`.
    pub(crate) fn children(&self, index: usize) -> Children<'_, 'a> {
        Children {
            records: self,
            next: index.saturating_add(1),
            end: self.end(index),
        }
    }
}

/// The direct children of a record, in order.
#[derive(Debug)]
pub(crate) struct Children<'r, 'a> {
    records: &'r Records<'a>,
    next: usize,
    end: usize,
}

impl Iterator for Children<'_, '_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        if self.next >= self.end {
            return None;
        }
        let index = self.next;
        self.next = self.records.end(index).max(index.saturating_add(1));
        Some(index)
    }
}

fn ends_of(items: &[Record<'_>]) -> Vec<usize> {
    let mut ends = vec![items.len(); items.len()];
    let mut open: Vec<usize> = Vec::new();
    for (index, record) in items.iter().enumerate() {
        while let Some(&top) = open.last() {
            if items
                .get(top)
                .is_some_and(|open| open.level >= record.level)
            {
                if let Some(end) = ends.get_mut(top) {
                    *end = index;
                }
                open.pop();
            } else {
                break;
            }
        }
        open.push(index);
    }
    ends
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// A reader of the fields of one record, which reads zero past its end so that a record from an
/// older version, which has fewer fields, reads with the missing ones at zero.
#[derive(Clone, Debug)]
pub(crate) struct Fields<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Fields<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    pub(crate) fn left(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    pub(crate) fn skip(&mut self, count: usize) {
        self.at = self.at.saturating_add(count).min(self.data.len());
    }

    pub(crate) fn seek(&mut self, at: usize) {
        self.at = at.min(self.data.len());
    }

    pub(crate) fn u8(&mut self) -> u8 {
        let value = self.data.get(self.at).copied().unwrap_or(0);
        self.skip(1);
        value
    }

    pub(crate) fn u16(&mut self) -> u16 {
        let low = u16::from(self.u8());
        let high = u16::from(self.u8());
        low | (high << 8)
    }

    pub(crate) fn u32(&mut self) -> u32 {
        let low = u32::from(self.u16());
        let high = u32::from(self.u16());
        low | (high << 16)
    }

    /// A string of `units` UTF-16 code units, cut to what is left.
    pub(crate) fn utf16(&mut self, units: usize) -> String {
        let units = units.min(self.left() / 2);
        let text = self
            .data
            .get(self.at..self.at.saturating_add(units * 2))
            .unwrap_or_default();
        self.skip(units * 2);
        decode_utf16(text)
    }

    /// A string that a `u16` count of code units precedes.
    pub(crate) fn counted_utf16(&mut self) -> String {
        let units = usize::from(self.u16());
        self.utf16(units)
    }
}

pub(crate) fn decode_utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
#[path = "records.test.rs"]
mod tests;

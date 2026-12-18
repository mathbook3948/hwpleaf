use crate::budget::Budget;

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

/// A reader of the records of one stream, one after the other.
///
/// Records are stored in pre-order, so the children of a record are the records that follow it
/// with a greater level. Nothing is indexed: a cursor holds only where it is, and reading all
/// the records of a stream takes memory in no proportion to how many there are.
#[derive(Clone, Debug)]
pub(crate) struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn header(&self) -> Option<(Record<'a>, usize)> {
        let header = word(self.bytes, self.at)?;
        let mut start = self.at.saturating_add(4);
        let mut size = usize::try_from(header >> 20).unwrap_or(usize::MAX);
        if header >> 20 == SIZE_ESCAPE {
            size = usize::try_from(word(self.bytes, start)?).unwrap_or(usize::MAX);
            start = start.saturating_add(4);
        }
        let end = start.checked_add(size)?;
        let data = self.bytes.get(start..end)?;
        let record = Record {
            tag: u16::try_from(header & 0x3FF).unwrap_or(0),
            level: u16::try_from((header >> 10) & 0x3FF).unwrap_or(0),
            data,
        };
        Some((record, end))
    }

    /// The record the cursor is at, without reading it.
    pub(crate) fn peek(&self) -> Option<Record<'a>> {
        self.header().map(|(record, _)| record)
    }

    /// The record the cursor is at and the offset in the stream just after it.
    pub(crate) fn peek_end(&self) -> Option<(Record<'a>, usize)> {
        self.header()
    }

    /// Reads the record the cursor is at, counting it against `budget`, which a failed charge
    /// leaves with no record to give.
    pub(crate) fn take(&mut self, budget: &mut Budget) -> Option<Record<'a>> {
        let (record, next) = self.header()?;
        if !budget.record() {
            return None;
        }
        crate::work::add(1);
        self.at = next;
        Some(record)
    }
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

/// Text from UTF-16 code units, with bad units replaced and noncharacters dropped.
pub(crate) fn decode_units(units: &[u16]) -> String {
    crate::source::without_noncharacters(&String::from_utf16_lossy(units)).into_owned()
}

fn decode_utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    decode_units(&units)
}

#[cfg(test)]
#[path = "records.test.rs"]
mod tests;

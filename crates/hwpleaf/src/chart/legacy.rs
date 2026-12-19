use crate::budget::Budget;
use crate::le;
use crate::source::Chart;
use crate::source::ChartSeries;

const FIRST_CLASS: usize = 40;
const OPENING: [&[u8]; 4] = [b"VtChart", b"VtDataGrid", b"VtMatrix", b"VtCollection"];
const OBJECT: &[u8] = b"VtObject";
const VALUE: &[u8] = b"VtValue";
const STRING: &[u8] = b"VtString";
const DOUBLE: &[u8] = b"VtDouble";
const EMPTY_CELL: u32 = u32::MAX;
const DOUBLE_END: u16 = u16::MAX;
const SMALLEST_CELL: usize = 4;

/// The data sheet of a chart that a `Contents` stream keeps as a `VtChart` object stream, as
/// Hancom Office before 2018 saved one, or `None` when the stream holds no sheet this reads.
/// The sheet's first row names the series and its first column names the categories, so the
/// chart's table repeats the sheet as it stands. Each text must carry its UTF-16 copy.
pub(super) fn read(contents: &[u8], budget: &mut Budget) -> Option<Chart> {
    let mut stream = Stream {
        bytes: contents,
        at: FIRST_CLASS,
        classes: Vec::new(),
    };
    for (index, name) in OPENING.iter().enumerate() {
        stream.expect(name)?;
        if index == 0 {
            stream.u32()?;
        }
    }
    stream.u16()?;
    stream.expect(OBJECT)?;
    let rows = usize::from(stream.u16()?);
    let columns = usize::from(stream.u16()?);
    let cells = rows.checked_mul(columns)?;
    let left = contents.len().saturating_sub(stream.at);
    if columns < 2 || rows < 2 || cells > left / SMALLEST_CELL {
        return None;
    }
    let mut labels = Vec::new();
    let count = columns - 1;
    if !budget.node::<Vec<ChartSeries>>(count.saturating_mul(size_of::<ChartSeries>())) {
        return None;
    }
    let mut series = vec![ChartSeries::default(); count];
    for cell in 0..cells {
        crate::work::add(1);
        let Some(text) = stream.cell()? else {
            continue;
        };
        if !budget.node::<(u64, String)>(text.capacity()) {
            return None;
        }
        let (row, column) = (cell / columns, cell % columns);
        if row == 0 {
            if column > 0 {
                series[column - 1].name = text;
            }
            continue;
        }
        let point = u64::try_from(row - 1).ok()?;
        match column {
            0 => labels.push((point, text)),
            _ => series[column - 1].values.push((point, text)),
        }
    }
    if series.iter().all(|one| one.values.is_empty()) {
        return None;
    }
    series[0].categories = labels;
    if !budget.node::<Chart>(0) {
        return None;
    }
    Some(Chart {
        series,
        ..Chart::default()
    })
}

struct Stream<'b> {
    bytes: &'b [u8],
    at: usize,
    classes: Vec<&'b [u8]>,
}

impl<'b> Stream<'b> {
    fn u16(&mut self) -> Option<u16> {
        let value = le::u16_at(self.bytes, self.at)?;
        self.at += 2;
        Some(value)
    }

    fn u32(&mut self) -> Option<u32> {
        let value = le::u32_at(self.bytes, self.at)?;
        self.at += 4;
        Some(value)
    }

    fn take(&mut self, count: usize) -> Option<&'b [u8]> {
        let end = self.at.checked_add(count)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    fn class(&mut self) -> Option<&'b [u8]> {
        let index = usize::try_from(self.u32()?).ok()?;
        if let Some(name) = self.classes.get(index) {
            return Some(name);
        }
        if index != self.classes.len() {
            return None;
        }
        let length = usize::from(self.u16()?);
        let name = self.take(length)?.strip_suffix(&[0])?;
        self.u16()?;
        self.classes.push(name);
        Some(name)
    }

    fn expect(&mut self, name: &[u8]) -> Option<()> {
        (self.class()? == name).then_some(())
    }

    fn cell(&mut self) -> Option<Option<String>> {
        if self.u32()? == EMPTY_CELL {
            return Some(None);
        }
        let class = self.class()?;
        let text = if class == STRING {
            let length = usize::from(self.u16()?);
            let text = wide_copy(self.take(length)?)?;
            self.take(1)?;
            text
        } else if class == DOUBLE {
            let value = f64::from_bits(le::u64_at(self.bytes, self.at)?);
            self.at += 8;
            if self.u16()? != DOUBLE_END {
                return None;
            }
            if !value.is_finite() {
                return self.close(None);
            }
            super::significant(value).to_string()
        } else {
            return None;
        };
        self.close(Some(text))
    }

    fn close(&mut self, text: Option<String>) -> Option<Option<String>> {
        self.expect(VALUE)?;
        self.expect(OBJECT)?;
        Some(text)
    }
}

fn wide_copy(text: &[u8]) -> Option<String> {
    let narrow_end = text.iter().position(|byte| *byte == 0)?;
    let wide = text.get(narrow_end.checked_add(2)?..)?;
    let units = le::units(wide);
    let (last, units) = units.split_last()?;
    if *last != 0 || wide.len() % 2 != 0 {
        return None;
    }
    String::from_utf16(units).ok()
}

#[cfg(test)]
#[path = "legacy.test.rs"]
mod tests;

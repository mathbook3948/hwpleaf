use std::collections::HashMap;
use std::collections::HashSet;

use crate::budget::Budget;
use crate::le;
use crate::source::Chart;
use crate::source::ChartAxis;
use crate::source::ChartSeries;

const BOF: u16 = 0x0809;
const EOF: u16 = 0x000A;
const CONTINUE: u16 = 0x003C;
const BOUND_SHEET: u16 = 0x0085;
const WINDOW: u16 = 0x003D;
const DATE_MODE: u16 = 0x0022;
const SHARED_STRINGS: u16 = 0x00FC;
const EXTERN_SHEET: u16 = 0x0017;
const SUP_BOOK: u16 = 0x01AE;
const CELL_FORMAT: u16 = 0x00E0;
const NUMBER_FORMAT: u16 = 0x041E;
const LABEL_SST: u16 = 0x00FD;
const LABEL: u16 = 0x0204;
const NUMBER: u16 = 0x0203;
const RK: u16 = 0x027E;
const MUL_RK: u16 = 0x00BD;
const FORMULA: u16 = 0x0006;
const STRING: u16 = 0x0207;
const SERIES: u16 = 0x1003;
const SERIES_TEXT: u16 = 0x100D;
const TEXT: u16 = 0x1025;
const OBJECT_LINK: u16 = 0x1027;
const BEGIN: u16 = 0x1033;
const END: u16 = 0x1034;
const LINK: u16 = 0x1051;

const CHART_SHEET: u8 = 2;
const SELF_REFERENCE: [u8; 2] = [0x01, 0x04];
const ACTIVE_SHEET_AT: usize = 10;
const FORMULA_TEXT: u8 = 0;
const FORMULA_NOT_NUMBER: [u8; 2] = [0xFF, 0xFF];

const NAME: u8 = 0;
const VALUES: u8 = 1;
const CATEGORIES: u8 = 2;
const REFERENCE: u8 = 2;

const TITLE: u16 = 1;
const VALUE_AXIS: u16 = 2;
const CATEGORY_AXIS: u16 = 3;
const SERIES_AXIS: u16 = 7;

const REF_3D: [u8; 3] = [0x3A, 0x5A, 0x7A];
const AREA_3D: [u8; 3] = [0x3B, 0x5B, 0x7B];
const UNION: u8 = 0x10;
const PARENTHESES: u8 = 0x15;
const COLUMN_BITS: u16 = 0x3FFF;

const BUILT_IN_FORMATS: [(u16, &str); 15] = [
    (1, "0"),
    (2, "0.00"),
    (3, "#,##0"),
    (4, "#,##0.00"),
    (9, "0%"),
    (10, "0.00%"),
    (14, "yyyy-mm-dd"),
    (15, "d-mmm-yy"),
    (16, "d-mmm"),
    (17, "mmm-yy"),
    (18, "h:mm AM/PM"),
    (19, "h:mm:ss AM/PM"),
    (20, "h:mm"),
    (21, "h:mm:ss"),
    (22, "yyyy-mm-dd h:mm"),
];
const MAX_POINTS: usize = 100_000;

/// The chart that a BIFF8 `Workbook` stream shows on its active sheet, as Excel and Hancell keep
/// one embedded in a document, with the series data taken from the worksheet cells the chart
/// refers to, or `None` when the active sheet is not a chart or the stream cannot be read.
pub(super) fn read(workbook: &[u8], budget: &mut Budget) -> Option<Chart> {
    let globals = Globals::read(workbook, budget)?;
    let &(offset, kind) = globals.sheets.get(globals.active)?;
    if kind != CHART_SHEET {
        return None;
    }
    let plot = Plot::read(workbook, offset, budget)?;
    let mut points = 0usize;
    let mut keyed = Vec::new();
    for one in &plot.series {
        let mut keys = |areas: &[Area]| -> Option<Vec<Key>> {
            let keys = globals.keys(areas, MAX_POINTS.checked_sub(points)?)?;
            points = points.checked_add(keys.len())?;
            budget
                .node::<Vec<Key>>(keys.len().saturating_mul(size_of::<Key>()))
                .then_some(keys)
        };
        keyed.push([keys(&one.name)?, keys(&one.values)?, keys(&one.categories)?]);
    }
    let wanted: HashSet<Key> = keyed.iter().flatten().flatten().copied().collect();
    if !budget.bytes(wanted.len().saturating_mul(size_of::<Key>() * 2)) {
        return None;
    }
    let sheets: HashSet<usize> = wanted.iter().map(|&(sheet, _, _)| sheet).collect();
    let mut cells = HashMap::new();
    for sheet in sheets {
        let &(offset, _) = globals.sheets.get(sheet)?;
        read_cells(
            workbook, offset, sheet, &wanted, &globals, &mut cells, budget,
        )?;
    }
    let mut series = Vec::new();
    for (one, [name, values, categories]) in plot.series.iter().zip(&keyed) {
        let mut list = |keys: &[Key]| -> Option<Vec<(u64, String)>> {
            let mut out = Vec::new();
            for (index, key) in keys.iter().enumerate() {
                crate::work::add(1);
                if let Some(text) = cells.get(key) {
                    if !budget.node::<(u64, String)>(text.len()) {
                        return None;
                    }
                    out.push((u64::try_from(index).ok()?, text.clone()));
                }
            }
            Some(out)
        };
        let values = list(values)?;
        let categories = list(categories)?;
        let name = list(name)?
            .into_iter()
            .next()
            .map(|(_, name)| name)
            .unwrap_or_else(|| one.cached_name.clone());
        if !budget.node::<ChartSeries>(name.len()) {
            return None;
        }
        series.push(ChartSeries {
            name: super::collapsed(&name),
            categories,
            values,
        });
    }
    if !budget.node::<Chart>(plot.title.capacity()) {
        return None;
    }
    Some(Chart {
        title: plot.title,
        across: plot.across,
        series,
        axes: plot.axes,
    })
}

type Key = (usize, u16, u16);

#[derive(Clone, Copy)]
struct Area {
    extern_index: u16,
    first_row: u16,
    last_row: u16,
    first_column: u16,
    last_column: u16,
}

struct Globals {
    sheets: Vec<(usize, u8)>,
    active: usize,
    from_1904: bool,
    strings: Vec<String>,
    books: Vec<bool>,
    externs: Vec<(u16, u16, u16)>,
    cell_formats: Vec<u16>,
    codes: HashMap<u16, String>,
}

impl Globals {
    fn read(workbook: &[u8], budget: &mut Budget) -> Option<Self> {
        let mut globals = Self {
            sheets: Vec::new(),
            active: 0,
            from_1904: false,
            strings: Vec::new(),
            books: Vec::new(),
            externs: Vec::new(),
            cell_formats: Vec::new(),
            codes: HashMap::new(),
        };
        let mut records = Records::new(workbook, 0);
        let (kind, _) = records.next()?;
        if kind != BOF {
            return None;
        }
        while let Some((kind, data)) = records.next() {
            crate::work::add(1);
            match kind {
                EOF => return Some(globals),
                BOUND_SHEET => {
                    let offset = usize::try_from(le::u32_at(data, 0)?).ok()?;
                    if !budget.node::<(usize, u8)>(0) {
                        return None;
                    }
                    globals.sheets.push((offset, *data.get(5)?));
                }
                WINDOW => {
                    globals.active = usize::from(le::u16_at(data, ACTIVE_SHEET_AT)?);
                }
                DATE_MODE => globals.from_1904 = le::u16_at(data, 0)? == 1,
                SUP_BOOK => {
                    if !budget.node::<bool>(0) {
                        return None;
                    }
                    globals.books.push(data.get(2..4)? == SELF_REFERENCE);
                }
                EXTERN_SHEET => {
                    let mut text = Text::new(records.continued(data));
                    let count = usize::from(text.u16()?);
                    if !budget.bytes(count.saturating_mul(size_of::<(u16, u16, u16)>())) {
                        return None;
                    }
                    for _ in 0..count {
                        globals
                            .externs
                            .push((text.u16()?, text.u16()?, text.u16()?));
                    }
                }
                CELL_FORMAT => {
                    if !budget.node::<u16>(0) {
                        return None;
                    }
                    globals.cell_formats.push(le::u16_at(data, 2)?);
                }
                NUMBER_FORMAT => {
                    let code = le::u16_at(data, 0)?;
                    let mut text = Text::new(vec![data.get(2..)?]);
                    let length = text.u16()?;
                    let format = text.unicode(length)?;
                    if !budget.node::<String>(format.capacity()) {
                        return None;
                    }
                    globals.codes.insert(code, format);
                }
                SHARED_STRINGS => {
                    globals.strings = shared_strings(records.continued(data), budget)?;
                }
                _ => {}
            }
        }
        None
    }

    fn sheet_of(&self, extern_index: u16) -> Option<usize> {
        let &(book, first, last) = self.externs.get(usize::from(extern_index))?;
        if first != last || !*self.books.get(usize::from(book))? {
            return None;
        }
        Some(usize::from(first))
    }

    fn keys(&self, areas: &[Area], limit: usize) -> Option<Vec<Key>> {
        let mut keys = Vec::new();
        for area in areas {
            let sheet = self.sheet_of(area.extern_index)?;
            let rows = usize::from(area.last_row.checked_sub(area.first_row)?) + 1;
            let columns = usize::from(area.last_column.checked_sub(area.first_column)?) + 1;
            if keys.len().saturating_add(rows.saturating_mul(columns)) > limit {
                return None;
            }
            for row in area.first_row..=area.last_row {
                for column in area.first_column..=area.last_column {
                    keys.push((sheet, row, column));
                }
            }
        }
        Some(keys)
    }

    fn format(&self, value: f64, cell_format: u16) -> String {
        let code = self
            .cell_formats
            .get(usize::from(cell_format))
            .and_then(|number_format| {
                self.codes
                    .get(number_format)
                    .map(String::as_str)
                    .or_else(|| {
                        BUILT_IN_FORMATS
                            .iter()
                            .find(|(index, _)| index == number_format)
                            .map(|(_, code)| *code)
                    })
            })
            .unwrap_or_default();
        super::formatted(value, code, self.from_1904)
    }
}

fn read_cells(
    workbook: &[u8],
    offset: usize,
    sheet: usize,
    wanted: &HashSet<Key>,
    globals: &Globals,
    cells: &mut HashMap<Key, String>,
    budget: &mut Budget,
) -> Option<()> {
    let mut records = Records::new(workbook, offset);
    let (BOF, _) = records.next()? else {
        return None;
    };
    let mut depth = 0usize;
    let mut text_formula = None;
    while let Some((kind, data)) = records.next() {
        crate::work::add(1);
        let place = |data: &[u8]| Some((le::u16_at(data, 0)?, le::u16_at(data, 2)?));
        let mut found: Vec<(u16, u16, String)> = Vec::new();
        match kind {
            BOF => depth += 1,
            EOF if depth == 0 => return Some(()),
            EOF => depth -= 1,
            _ if depth > 0 => {}
            LABEL_SST => {
                let (row, column) = place(data)?;
                let index = usize::try_from(le::u32_at(data, 6)?).ok()?;
                if let Some(text) = globals.strings.get(index) {
                    found.push((row, column, text.clone()));
                }
            }
            LABEL | STRING => {
                let (start, parts) = if kind == LABEL {
                    (Some(place(data)?), vec![data.get(6..)?])
                } else {
                    (text_formula.take(), records.continued(data))
                };
                let mut text = Text::new(parts);
                if let (Some((row, column)), Some(read)) =
                    (start, text.u16().and_then(|count| text.unicode(count)))
                {
                    found.push((row, column, read));
                }
            }
            NUMBER => {
                let (row, column) = place(data)?;
                let value = f64::from_bits(le::u64_at(data, 6)?);
                found.push((row, column, globals.format(value, le::u16_at(data, 4)?)));
            }
            RK => {
                let (row, column) = place(data)?;
                let value = rk(le::u32_at(data, 6)?);
                found.push((row, column, globals.format(value, le::u16_at(data, 4)?)));
            }
            MUL_RK => {
                let (row, first) = place(data)?;
                let count = data.len().checked_sub(6)? / 6;
                for index in 0..count {
                    let at = 4 + index * 6;
                    let column = first.checked_add(u16::try_from(index).ok()?)?;
                    let value = rk(le::u32_at(data, at + 2)?);
                    found.push((row, column, globals.format(value, le::u16_at(data, at)?)));
                }
            }
            FORMULA => {
                let (row, column) = place(data)?;
                let value = data.get(6..14)?;
                text_formula = None;
                if value.get(6..8)? != FORMULA_NOT_NUMBER {
                    let number = f64::from_bits(le::u64_at(value, 0)?);
                    found.push((row, column, globals.format(number, le::u16_at(data, 4)?)));
                } else if value[0] == FORMULA_TEXT {
                    text_formula = Some((row, column));
                }
            }
            _ => {}
        }
        for (row, column, text) in found {
            if !text.is_empty() && wanted.contains(&(sheet, row, column)) {
                if !budget.node::<(usize, u16, u16, String)>(text.capacity()) {
                    return None;
                }
                cells.insert((sheet, row, column), text);
            }
        }
    }
    None
}

fn rk(value: u32) -> f64 {
    let number = if value & 2 == 0 {
        f64::from_bits(u64::from(value & !3) << 32)
    } else {
        f64::from(value.cast_signed() >> 2)
    };
    if value & 1 == 0 {
        number
    } else {
        number / 100.0
    }
}

#[derive(Default)]
struct PlotSeries {
    name: Vec<Area>,
    cached_name: String,
    values: Vec<Area>,
    categories: Vec<Area>,
}

#[derive(Default)]
struct Plot {
    title: String,
    across: String,
    series: Vec<PlotSeries>,
    axes: Vec<(ChartAxis, String)>,
}

struct Label {
    depth: usize,
    link: Option<u16>,
    text: String,
}

impl Plot {
    fn read(workbook: &[u8], offset: usize, budget: &mut Budget) -> Option<Self> {
        let mut plot = Self::default();
        let mut records = Records::new(workbook, offset);
        let (BOF, _) = records.next()? else {
            return None;
        };
        let mut depth = 0usize;
        let mut series_depth = None;
        let mut text_at = None;
        let mut labels: Vec<Label> = Vec::new();
        let mut last_link = None;
        while let Some((kind, data)) = records.next() {
            crate::work::add(1);
            match kind {
                EOF => return Some(plot),
                BEGIN => {
                    depth += 1;
                    if text_at.take() == Some(depth - 1) {
                        if !budget.node::<Label>(0) {
                            return None;
                        }
                        labels.push(Label {
                            depth,
                            link: None,
                            text: String::new(),
                        });
                    }
                }
                END => {
                    if labels.last().is_some_and(|label| label.depth == depth) {
                        let label = labels.pop()?;
                        plot.place(label);
                    }
                    if series_depth == Some(depth) {
                        series_depth = None;
                    }
                    depth = depth.checked_sub(1)?;
                }
                SERIES => {
                    if !budget.node::<PlotSeries>(0) {
                        return None;
                    }
                    plot.series.push(PlotSeries::default());
                    series_depth = Some(depth + 1);
                }
                TEXT => text_at = Some(depth),
                OBJECT_LINK => {
                    if let Some(label) = labels.last_mut().filter(|label| label.depth == depth) {
                        label.link = le::u16_at(data, 0);
                    }
                }
                SERIES_TEXT => {
                    let mut text = Text::new(vec![data.get(2..)?]);
                    let read = text.byte().and_then(|count| text.unicode(u16::from(count)));
                    let read = read.unwrap_or_default();
                    if !budget.bytes(read.len()) {
                        return None;
                    }
                    if let Some(label) = labels.last_mut().filter(|label| label.depth == depth) {
                        label.text = read;
                    } else if series_depth == Some(depth) && last_link == Some(NAME) {
                        let one = plot.series.last_mut()?;
                        one.cached_name = read;
                    }
                }
                LINK if series_depth == Some(depth) && labels.is_empty() => {
                    let id = *data.first()?;
                    last_link = Some(id);
                    let areas = if *data.get(1)? == REFERENCE {
                        let length = usize::from(le::u16_at(data, 6)?);
                        areas(data.get(8..8 + length)?).unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    if !budget.bytes(areas.len().saturating_mul(size_of::<Area>())) {
                        return None;
                    }
                    let one = plot.series.last_mut()?;
                    match id {
                        NAME => one.name = areas,
                        VALUES => one.values = areas,
                        CATEGORIES => one.categories = areas,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn place(&mut self, label: Label) {
        let text = super::collapsed(&label.text);
        if text.is_empty() {
            return;
        }
        match label.link {
            Some(TITLE) => self.title = text,
            Some(CATEGORY_AXIS) => self.across = text,
            Some(VALUE_AXIS) => self.axes.push((ChartAxis::Value, text)),
            Some(SERIES_AXIS) => self.axes.push((ChartAxis::Series, text)),
            _ => {}
        }
    }
}

fn areas(formula: &[u8]) -> Option<Vec<Area>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(&token) = formula.get(at) {
        if REF_3D.contains(&token) {
            let row = le::u16_at(formula, at + 3)?;
            let column = le::u16_at(formula, at + 5)? & COLUMN_BITS;
            out.push(Area {
                extern_index: le::u16_at(formula, at + 1)?,
                first_row: row,
                last_row: row,
                first_column: column,
                last_column: column,
            });
            at += 7;
        } else if AREA_3D.contains(&token) {
            out.push(Area {
                extern_index: le::u16_at(formula, at + 1)?,
                first_row: le::u16_at(formula, at + 3)?,
                last_row: le::u16_at(formula, at + 5)?,
                first_column: le::u16_at(formula, at + 7)? & COLUMN_BITS,
                last_column: le::u16_at(formula, at + 9)? & COLUMN_BITS,
            });
            at += 11;
        } else if token == UNION || token == PARENTHESES {
            at += 1;
        } else {
            return None;
        }
    }
    Some(out)
}

fn shared_strings(parts: Vec<&[u8]>, budget: &mut Budget) -> Option<Vec<String>> {
    let mut text = Text::new(parts);
    text.u32()?;
    let count = usize::try_from(text.u32()?).ok()?;
    let mut strings = Vec::new();
    for _ in 0..count {
        crate::work::add(1);
        let Some(length) = text.u16() else {
            break;
        };
        let read = text.unicode(length)?;
        if !budget.node::<String>(read.capacity()) {
            return None;
        }
        strings.push(read);
    }
    Some(strings)
}

struct Records<'b> {
    bytes: &'b [u8],
    at: usize,
}

impl<'b> Records<'b> {
    fn new(bytes: &'b [u8], at: usize) -> Self {
        Self { bytes, at }
    }

    fn peek(&self) -> Option<(u16, &'b [u8])> {
        let kind = le::u16_at(self.bytes, self.at)?;
        let length = usize::from(le::u16_at(self.bytes, self.at + 2)?);
        let start = self.at.checked_add(4)?;
        Some((kind, self.bytes.get(start..start.checked_add(length)?)?))
    }

    fn next(&mut self) -> Option<(u16, &'b [u8])> {
        let record = self.peek()?;
        self.at += 4 + record.1.len();
        Some(record)
    }

    fn continued(&mut self, data: &'b [u8]) -> Vec<&'b [u8]> {
        let mut parts = vec![data];
        while let Some((CONTINUE, more)) = self.peek() {
            crate::work::add(1);
            parts.push(more);
            self.next();
        }
        parts
    }
}

struct Text<'b> {
    parts: Vec<&'b [u8]>,
    part: usize,
    at: usize,
}

impl<'b> Text<'b> {
    fn new(parts: Vec<&'b [u8]>) -> Self {
        Self {
            parts,
            part: 0,
            at: 0,
        }
    }

    fn byte(&mut self) -> Option<u8> {
        loop {
            let part = self.parts.get(self.part)?;
            if let Some(&byte) = part.get(self.at) {
                self.at += 1;
                return Some(byte);
            }
            self.part += 1;
            self.at = 0;
        }
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes([self.byte()?, self.byte()?]))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from(self.u16()?) | (u32::from(self.u16()?) << 16))
    }

    fn skip(&mut self, count: usize) -> Option<()> {
        for _ in 0..count {
            self.byte()?;
        }
        Some(())
    }

    fn unicode(&mut self, length: u16) -> Option<String> {
        let flags = self.byte()?;
        let runs = if flags & 0x08 == 0 { 0 } else { self.u16()? };
        let extra = if flags & 0x04 == 0 { 0 } else { self.u32()? };
        let mut wide = flags & 0x01 != 0;
        let mut units = Vec::new();
        for _ in 0..length {
            if self.parts.get(self.part)?.len() == self.at {
                self.part += 1;
                self.at = 0;
                wide = self.byte()? & 0x01 != 0;
            }
            units.push(if wide {
                self.u16()?
            } else {
                u16::from(self.byte()?)
            });
        }
        self.skip(usize::from(runs) * 4)?;
        self.skip(usize::try_from(extra).ok()?)?;
        Some(String::from_utf16_lossy(&units))
    }
}

#[cfg(test)]
#[path = "biff.test.rs"]
mod tests;

use std::collections::HashMap;
use std::collections::VecDeque;

use crate::hwp5::records::Fields;
use crate::hwp5::records::Records;
use crate::source::AutoNumberKind;
use crate::source::Caption;
use crate::source::CaptionSide;
use crate::source::Cell;
use crate::source::Control;
use crate::source::Field;
use crate::source::FieldKind;
use crate::source::HeaderFooterKind;
use crate::source::Inline;
use crate::source::NoteKind;
use crate::source::Paragraph;
use crate::source::Section;
use crate::source::Shape;
use crate::source::ShapeKind;
use crate::source::Table;

const PARA_HEADER: u16 = 0x42;
const PARA_TEXT: u16 = 0x43;
const PARA_CHAR_SHAPE: u16 = 0x44;
const PARA_LINE_SEG: u16 = 0x45;
const CTRL_HEADER: u16 = 0x47;
const LIST_HEADER: u16 = 0x48;
const SHAPE_COMPONENT: u16 = 0x4C;
const TABLE: u16 = 0x4D;
const SHAPE_COMPONENT_PICTURE: u16 = 0x55;
const CTRL_DATA: u16 = 0x57;
const EQEDIT: u16 = 0x58;

const SECTION_DEFINITION: u32 = id(b"secd");
const TABLE_CONTROL: u32 = id(b"tbl ");
const SHAPE_CONTROL: u32 = id(b"gso ");
const EQUATION: u32 = id(b"eqed");
const FOOTNOTE: u32 = id(b"fn  ");
const ENDNOTE: u32 = id(b"en  ");
const HEADER: u32 = id(b"head");
const FOOTER: u32 = id(b"foot");
const BOOKMARK: u32 = id(b"bokm");
const AUTO_NUMBER: u32 = id(b"atno");
const HIDDEN_COMMENT: u32 = id(b"tcmt");
const PICTURE: u32 = id(b"$pic");
const CONTAINER: u32 = id(b"$con");
const HYPERLINK: u32 = id(b"%hlk");
const CLICK_HERE: u32 = id(b"%clk");

const MAX_DEPTH: usize = 128;
const FIRST_LINE_OF_PAGE: u32 = 1;
const PICTURE_BIN_ITEM_AT: usize = 71;
const COMMON_DESCRIPTION_AT: usize = 44;
const CELL_COLUMN_AT: usize = 8;
const CAPTION_DIRECTION_AT: usize = 8;
const UNITS_PER_EXTENDED: usize = 8;
const LINE_SEGMENT_FLAGS_AT: usize = 32;

const fn id(name: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*name)
}

/// Reads the paragraphs of one `BodyText` section stream.
pub(crate) fn read_section(records: &Records<'_>, max_depth: usize) -> Section {
    let mut reader = Reader {
        records,
        max_depth: max_depth.min(MAX_DEPTH),
        outline: None,
        page_start: None,
    };
    let paragraphs = reader.paragraphs(0, records.len(), 0);
    Section {
        paragraphs,
        outline_numbering: reader.outline,
        page_start: reader.page_start,
    }
}

struct Reader<'r, 'a> {
    records: &'r Records<'a>,
    max_depth: usize,
    outline: Option<usize>,
    page_start: Option<u32>,
}

struct Pending {
    index: usize,
    id: u32,
}

impl Reader<'_, '_> {
    fn paragraphs(&mut self, start: usize, end: usize, depth: usize) -> Vec<Paragraph> {
        let mut paragraphs = Vec::new();
        let mut index = start;
        while index < end {
            if self
                .records
                .get(index)
                .is_some_and(|r| r.tag == PARA_HEADER)
            {
                paragraphs.push(self.paragraph(index, depth));
            }
            index = self.records.end(index).max(index.saturating_add(1));
        }
        paragraphs
    }

    fn list(&mut self, header: usize, parent_end: usize, depth: usize) -> (Vec<Paragraph>, usize) {
        let Some(record) = self.records.get(header) else {
            return (Vec::new(), parent_end);
        };
        let level = record.level;
        let wanted = usize::from(Fields::new(record.data).u16());
        let mut paragraphs = Vec::new();
        let mut next = header.saturating_add(1);
        let own_end = self.records.end(header);
        while next < own_end && paragraphs.len() < wanted {
            if self.records.get(next).is_some_and(|r| r.tag == PARA_HEADER) {
                paragraphs.push(self.paragraph(next, depth));
            }
            next = self.records.end(next).max(next.saturating_add(1));
        }
        let mut after = own_end.max(header.saturating_add(1));
        while after < parent_end && paragraphs.len() < wanted {
            let Some(sibling) = self.records.get(after) else {
                break;
            };
            if sibling.tag != PARA_HEADER || sibling.level != level {
                break;
            }
            paragraphs.push(self.paragraph(after, depth));
            after = self.records.end(after).max(after.saturating_add(1));
        }
        (paragraphs, after)
    }

    fn paragraph(&mut self, index: usize, depth: usize) -> Paragraph {
        let Some(header) = self.records.get(index) else {
            return Paragraph::default();
        };
        let mut fields = Fields::new(header.data);
        fields.skip(8);
        let para_shape = usize::from(fields.u16());
        let style = usize::from(fields.u8());
        let divide = fields.u8();
        let mut paragraph = Paragraph {
            para_shape,
            style,
            page_break: divide & 0x04 != 0,
            column_break: divide & 0x08 != 0,
            ..Paragraph::default()
        };
        let mut text: &[u8] = &[];
        let mut runs: Vec<(u32, usize)> = Vec::new();
        let mut controls: Vec<Pending> = Vec::new();
        for child in self.records.children(index) {
            let Some(record) = self.records.get(child) else {
                continue;
            };
            match record.tag {
                PARA_TEXT => text = record.data,
                PARA_CHAR_SHAPE => runs = char_shape_runs(record.data),
                PARA_LINE_SEG => {
                    let mut fields = Fields::new(record.data);
                    fields.seek(LINE_SEGMENT_FLAGS_AT);
                    paragraph.starts_page = fields.u32() & FIRST_LINE_OF_PAGE != 0;
                }
                CTRL_HEADER => {
                    let id = Fields::new(record.data).u32();
                    controls.push(Pending { index: child, id });
                }
                _ => {}
            }
        }
        paragraph.content = self.content(text, &runs, &controls, depth);
        paragraph
    }

    fn content(
        &mut self,
        text: &[u8],
        runs: &[(u32, usize)],
        controls: &[Pending],
        depth: usize,
    ) -> Vec<Inline> {
        let units: Vec<u16> = text
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        let mut out = Vec::new();
        let mut buffer: Vec<u16> = Vec::new();
        let mut buffer_shape = 0usize;
        let mut run = 0usize;
        let mut queues: HashMap<u32, VecDeque<usize>> = HashMap::new();
        for pending in controls {
            queues
                .entry(pending.id)
                .or_default()
                .push_back(pending.index);
        }
        let mut position = 0usize;
        while let Some(&unit) = units.get(position) {
            crate::work::add(1);
            while runs
                .get(run.saturating_add(1))
                .is_some_and(|next| usize::try_from(next.0).is_ok_and(|at| at <= position))
            {
                run = run.saturating_add(1);
            }
            let shape = runs.get(run).map_or(0, |entry| entry.1);
            let width = match unit {
                1..=3 | 11 | 12 | 14..=18 | 21..=23 | 4..=9 | 19 | 20 => UNITS_PER_EXTENDED,
                _ => 1,
            };
            if unit >= 32 || matches!(unit, 24 | 30 | 31) {
                if !buffer.is_empty() && buffer_shape != shape {
                    flush(&mut out, &mut buffer, buffer_shape);
                }
                buffer_shape = shape;
                buffer.push(match unit {
                    24 => u16::from(b'-'),
                    30 | 31 => u16::from(b' '),
                    other => other,
                });
                position = position.saturating_add(1);
                continue;
            }
            if matches!(unit, 1..=12 | 14..=23) {
                flush(&mut out, &mut buffer, buffer_shape);
            }
            match unit {
                10 => out.push(Inline::LineBreak),
                9 => out.push(Inline::Tab),
                4 => out.push(Inline::Control(Box::new(Control::FieldEnd))),
                1..=3 | 11 | 12 | 14..=18 | 21..=23 => {
                    let wanted = embedded_id(&units, position);
                    let next = queues.get_mut(&wanted).and_then(VecDeque::pop_front);
                    if let Some(control) = next.and_then(|at| self.control(at, depth)) {
                        out.push(Inline::Control(Box::new(control)));
                    }
                }
                _ => {}
            }
            position = position.saturating_add(width);
        }
        flush(&mut out, &mut buffer, buffer_shape);
        out
    }

    fn control(&mut self, index: usize, depth: usize) -> Option<Control> {
        let record = self.records.get(index)?;
        let mut fields = Fields::new(record.data);
        let kind = fields.u32();
        if depth >= self.max_depth {
            return None;
        }
        let end = self.records.end(index);
        match kind {
            SECTION_DEFINITION => {
                fields.skip(14);
                let numbering = fields.u16();
                let page = fields.u16();
                self.outline = usize::from(numbering).checked_sub(1);
                self.page_start = (page > 0).then_some(u32::from(page));
                None
            }
            TABLE_CONTROL => Some(Control::Table(self.table(index, depth))),
            SHAPE_CONTROL => Some(Control::Shape(self.shape_object(index, depth))),
            EQUATION => Some(self.equation(index, depth)),
            FOOTNOTE | ENDNOTE => {
                let note = if kind == FOOTNOTE {
                    NoteKind::Footnote
                } else {
                    NoteKind::Endnote
                };
                let paragraphs = self.first_list(index, end, depth);
                Some(Control::Note {
                    kind: note,
                    paragraphs,
                })
            }
            HEADER | FOOTER => {
                let which = if kind == HEADER {
                    HeaderFooterKind::Header
                } else {
                    HeaderFooterKind::Footer
                };
                let paragraphs = self.first_list(index, end, depth);
                Some(Control::HeaderFooter {
                    kind: which,
                    paragraphs,
                })
            }
            HIDDEN_COMMENT => Some(Control::Hidden {
                paragraphs: self.first_list(index, end, depth),
            }),
            BOOKMARK => Some(Control::Bookmark(self.bookmark_name(index))),
            AUTO_NUMBER => {
                let attributes = fields.u32();
                let number = u32::from(fields.u16());
                let counted = match attributes & 0xF {
                    0 => AutoNumberKind::Page,
                    1 => AutoNumberKind::Footnote,
                    2 => AutoNumberKind::Endnote,
                    3 => AutoNumberKind::Figure,
                    4 => AutoNumberKind::Table,
                    5 => AutoNumberKind::Equation,
                    _ => AutoNumberKind::Other,
                };
                Some(Control::AutoNumber {
                    kind: counted,
                    number,
                })
            }
            other if other >> 24 == u32::from(b'%') => {
                fields.skip(5);
                let command = fields.counted_utf16();
                let kind = match other {
                    HYPERLINK => FieldKind::Hyperlink {
                        target: hyperlink_target(&command),
                    },
                    CLICK_HERE => FieldKind::ClickHere,
                    _ => FieldKind::Other(String::from_utf8_lossy(&other.to_be_bytes()).into()),
                };
                Some(Control::FieldBegin(Field { kind }))
            }
            _ => None,
        }
    }

    fn first_list(&mut self, index: usize, end: usize, depth: usize) -> Vec<Paragraph> {
        let mut next = index.saturating_add(1);
        while next < end {
            if self.records.get(next).is_some_and(|r| r.tag == LIST_HEADER) {
                return self.list(next, end, depth.saturating_add(1)).0;
            }
            next = self.records.end(next).max(next.saturating_add(1));
        }
        Vec::new()
    }

    fn table(&mut self, index: usize, depth: usize) -> Table {
        let end = self.records.end(index);
        let mut table = Table::default();
        let mut seen_table = false;
        let mut next = index.saturating_add(1);
        while next < end {
            let Some(record) = self.records.get(next) else {
                break;
            };
            match record.tag {
                TABLE => {
                    let mut fields = Fields::new(record.data);
                    fields.skip(4);
                    table.rows = u32::from(fields.u16());
                    table.cols = u32::from(fields.u16());
                    seen_table = true;
                    next = self.records.end(next).max(next.saturating_add(1));
                }
                LIST_HEADER if !seen_table => {
                    let (caption, after) = self.caption(next, end, depth);
                    table.caption = caption;
                    next = after;
                }
                LIST_HEADER => {
                    let mut fields = Fields::new(record.data);
                    fields.seek(CELL_COLUMN_AT);
                    let col = u32::from(fields.u16());
                    let row = u32::from(fields.u16());
                    let col_span = u32::from(fields.u16()).max(1);
                    let row_span = u32::from(fields.u16()).max(1);
                    let (paragraphs, after) = self.list(next, end, depth.saturating_add(1));
                    table.cells.push(Cell {
                        row,
                        col,
                        row_span,
                        col_span,
                        paragraphs,
                    });
                    next = after;
                }
                _ => next = self.records.end(next).max(next.saturating_add(1)),
            }
        }
        table
    }

    fn caption(&mut self, header: usize, end: usize, depth: usize) -> (Caption, usize) {
        let mut fields = Fields::new(self.records.get(header).map_or(&[][..], |r| r.data));
        fields.seek(CAPTION_DIRECTION_AT);
        let side = match fields.u32() & 3 {
            0 => CaptionSide::Left,
            1 => CaptionSide::Right,
            2 => CaptionSide::Top,
            _ => CaptionSide::Bottom,
        };
        let (paragraphs, after) = self.list(header, end, depth.saturating_add(1));
        (Caption { side, paragraphs }, after)
    }

    fn shape_object(&mut self, index: usize, depth: usize) -> Shape {
        let end = self.records.end(index);
        let description = self
            .records
            .get(index)
            .map(|record| common_description(record.data))
            .unwrap_or_default();
        let mut caption = Caption::default();
        let mut shape = Shape::default();
        let mut next = index.saturating_add(1);
        while next < end {
            let Some(record) = self.records.get(next) else {
                break;
            };
            match record.tag {
                LIST_HEADER => {
                    let (found, after) = self.caption(next, end, depth);
                    caption = found;
                    next = after;
                }
                SHAPE_COMPONENT => {
                    shape = self.shape_component(next, depth.saturating_add(1));
                    next = self.records.end(next).max(next.saturating_add(1));
                }
                _ => next = self.records.end(next).max(next.saturating_add(1)),
            }
        }
        shape.description = description;
        shape.caption = caption;
        shape
    }

    fn shape_component(&mut self, index: usize, depth: usize) -> Shape {
        let end = self.records.end(index);
        let kind = self
            .records
            .get(index)
            .map_or(0, |record| Fields::new(record.data).u32());
        let mut shape = Shape::default();
        let mut children = Vec::new();
        let mut next = index.saturating_add(1);
        while next < end {
            let Some(record) = self.records.get(next) else {
                break;
            };
            match record.tag {
                LIST_HEADER if shape.paragraphs.is_empty() => {
                    let (paragraphs, after) = self.list(next, end, depth.saturating_add(1));
                    shape.paragraphs = paragraphs;
                    next = after;
                    continue;
                }
                SHAPE_COMPONENT if kind == CONTAINER && depth < self.max_depth => {
                    children.push(self.shape_component(next, depth.saturating_add(1)));
                }
                SHAPE_COMPONENT_PICTURE if kind == PICTURE => {
                    let mut fields = Fields::new(record.data);
                    fields.seek(PICTURE_BIN_ITEM_AT);
                    let item = usize::from(fields.u16());
                    shape.kind = ShapeKind::Picture {
                        bin_item: item.checked_sub(1),
                    };
                }
                _ => {}
            }
            next = self.records.end(next).max(next.saturating_add(1));
        }
        if kind == CONTAINER {
            shape.kind = ShapeKind::Group(children);
        }
        shape
    }

    fn equation(&mut self, index: usize, depth: usize) -> Control {
        let description = self
            .records
            .get(index)
            .map(|record| common_description(record.data))
            .unwrap_or_default();
        let mut script = String::new();
        let mut caption = Caption::default();
        let end = self.records.end(index);
        let mut next = index.saturating_add(1);
        while next < end {
            let Some(record) = self.records.get(next) else {
                break;
            };
            match record.tag {
                EQEDIT => {
                    let mut fields = Fields::new(record.data);
                    fields.skip(4);
                    script = fields.counted_utf16();
                }
                LIST_HEADER => {
                    let (found, after) = self.caption(next, end, depth);
                    caption = found;
                    next = after;
                    continue;
                }
                _ => {}
            }
            next = self.records.end(next).max(next.saturating_add(1));
        }
        Control::Equation {
            script,
            description,
            caption,
        }
    }

    fn bookmark_name(&self, index: usize) -> String {
        for child in self.records.children(index) {
            if let Some(record) = self.records.get(child)
                && record.tag == CTRL_DATA
                && let Some(name) = parameter_string(record.data)
            {
                return name;
            }
        }
        String::new()
    }
}

fn flush(out: &mut Vec<Inline>, buffer: &mut Vec<u16>, char_shape: usize) {
    if buffer.is_empty() {
        return;
    }
    let text = String::from_utf16_lossy(buffer);
    buffer.clear();
    out.push(Inline::Text { text, char_shape });
}

fn embedded_id(units: &[u16], position: usize) -> u32 {
    let low = units.get(position.saturating_add(1)).copied().unwrap_or(0);
    let high = units.get(position.saturating_add(2)).copied().unwrap_or(0);
    u32::from(low) | (u32::from(high) << 16)
}

fn char_shape_runs(data: &[u8]) -> Vec<(u32, usize)> {
    let mut runs: Vec<(u32, usize)> = data
        .as_chunks::<8>()
        .0
        .iter()
        .map(|entry| {
            let start = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
            let shape = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]);
            (start, usize::try_from(shape).unwrap_or(usize::MAX))
        })
        .collect();
    runs.sort_by_key(|run| run.0);
    runs
}

fn common_description(data: &[u8]) -> String {
    let mut fields = Fields::new(data);
    fields.seek(COMMON_DESCRIPTION_AT);
    fields.counted_utf16()
}

fn hyperlink_target(command: &str) -> String {
    let mut target = String::new();
    let mut characters = command.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => target.extend(characters.next()),
            ';' => break,
            other => target.push(other),
        }
    }
    target.trim().to_string()
}

fn parameter_string(data: &[u8]) -> Option<String> {
    let mut fields = Fields::new(data);
    fields.skip(6);
    while fields.left() >= 4 {
        fields.skip(2);
        let kind = fields.u16();
        match kind {
            1 => return Some(fields.counted_utf16()),
            2 | 6 => fields.skip(1),
            3 | 7 => fields.skip(2),
            4 | 5 | 8 | 9 => fields.skip(4),
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
#[path = "body.test.rs"]
mod tests;

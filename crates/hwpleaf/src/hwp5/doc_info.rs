use crate::budget::Budget;
use crate::hwp5::records::Cursor;
use crate::hwp5::records::Fields;
use crate::source::Baseline;
use crate::source::BinItem;
use crate::source::Bullet;
use crate::source::CharShape;
use crate::source::Document;
use crate::source::Heading;
use crate::source::NumberFormat;
use crate::source::NumberLevel;
use crate::source::Numbering;
use crate::source::ParaShape;
use crate::source::Style;
use crate::source::SymbolFont;

const ID_MAPPINGS: u16 = 0x11;
const BIN_DATA: u16 = 0x12;
const FACE_NAME: u16 = 0x13;
const CHAR_SHAPE: u16 = 0x15;
const NUMBERING: u16 = 0x17;
const BULLET: u16 = 0x18;
const PARA_SHAPE: u16 = 0x19;
const STYLE: u16 = 0x1A;
const TRACK_CHANGE: u16 = 0x60;
const DELETION: u32 = 1;
const CHANGE_TYPE: u32 = 0xF;

const STORAGE: u16 = 2;
const STORAGE_EXTENSION: &str = "OLE";
const FONT_SLOTS: usize = 7;
const NUMBERING_LEVELS: usize = 7;
const EXTENDED_LEVELS: usize = 3;
const HEAD_SIZE: usize = 12;
const STRIKE_NOT_A_LINE: u32 = 15;
const EXTENDED_LEVEL_AT: usize = 54;
const LAST_BASIC_LEVEL: u8 = 6;
const FIRST_EXTENDED_LEVEL: u8 = 7;
const LAST_EXTENDED_LEVEL: u8 = 9;

/// Reads the definitions of the DocInfo stream into a document with no sections, and whether
/// each tracked change it lists, in order, is a deletion, charging each one to `budget`.
pub(crate) fn read(bytes: &[u8], budget: &mut Budget) -> (Document, Vec<bool>) {
    let mut document = Document::default();
    let mut deletions = Vec::new();
    let mut cursor = Cursor::new(bytes);
    let mut font_counts = [0usize; FONT_SLOTS];
    while let Some(record) = cursor.take(budget) {
        let mut fields = Fields::new(record.data);
        match record.tag {
            ID_MAPPINGS => {
                fields.skip(4);
                for count in &mut font_counts {
                    *count = usize::try_from(fields.u32()).unwrap_or(0);
                }
            }
            BIN_DATA => {
                let item = bin_item(&mut fields);
                let heap = match &item {
                    BinItem::Link { path }
                    | BinItem::Embedded { path }
                    | BinItem::Storage { path, .. } => path.len(),
                };
                if budget.node::<BinItem>(heap) {
                    document.bin_items.push(item);
                }
            }
            TRACK_CHANGE => {
                if budget.bytes(1) {
                    deletions.push(fields.u32() & CHANGE_TYPE == DELETION);
                }
            }
            FACE_NAME => {
                fields.skip(1);
                let name = fields.counted_utf16();
                if budget.node::<String>(name.len()) {
                    document.faces.push(name);
                }
            }
            CHAR_SHAPE => {
                if budget.node::<CharShape>(0) {
                    let shape = char_shape(&mut fields, &font_counts, &document.faces);
                    document.char_shapes.push(shape);
                }
            }
            NUMBERING => {
                let numbering = numbering(&mut fields);
                let heap: usize = numbering
                    .levels
                    .iter()
                    .map(|level| size_of::<NumberLevel>() + level.format.len())
                    .sum();
                if budget.node::<Numbering>(heap) {
                    document.numberings.push(numbering);
                }
            }
            BULLET => {
                if budget.node::<Bullet>(0) {
                    document.bullets.push(bullet(&mut fields));
                }
            }
            PARA_SHAPE => {
                if budget.node::<ParaShape>(0) {
                    document.para_shapes.push(para_shape(&mut fields));
                }
            }
            STYLE => {
                let style = style(&mut fields);
                if budget.node::<Style>(style.name.len() + style.english_name.len()) {
                    document.styles.push(style);
                }
            }
            _ => {}
        }
    }
    document.faces.truncate(font_counts[0]);
    (document, deletions)
}

fn bin_item(fields: &mut Fields<'_>) -> BinItem {
    let attributes = fields.u16();
    match attributes & 0xF {
        0 => {
            let path = fields.counted_utf16();
            BinItem::Link { path }
        }
        kind => {
            let id = u32::from(fields.u16());
            let mut extension = fields.counted_utf16();
            if kind == STORAGE && extension.is_empty() {
                extension = STORAGE_EXTENSION.to_string();
            }
            let path = if extension.is_empty() {
                format!("BinData/BIN{id:04X}")
            } else {
                format!("BinData/BIN{id:04X}.{extension}")
            };
            if kind == STORAGE {
                BinItem::Storage { path, chart: None }
            } else {
                BinItem::Embedded { path }
            }
        }
    }
}

fn char_shape(
    fields: &mut Fields<'_>,
    font_counts: &[usize; FONT_SLOTS],
    faces: &[String],
) -> CharShape {
    let ids: [usize; FONT_SLOTS] = std::array::from_fn(|_| usize::from(fields.u16()));
    let face = ids[0];
    let hangul_fonts = font_counts[0];
    let symbol_font = symbol_font(&ids, font_counts, faces);
    fields.seek(46);
    let attributes = fields.u32();
    let vertical = if attributes & (1 << 15) != 0 {
        Baseline::Superscript
    } else if attributes & (1 << 16) != 0 {
        Baseline::Subscript
    } else {
        Baseline::Normal
    };
    CharShape {
        italic: attributes & 1 != 0,
        bold: attributes & 2 != 0,
        underline: (attributes >> 2) & 3 == 1,
        strike: (attributes >> 18) & 7 != 0 && (attributes >> 26) & 0xF != STRIKE_NOT_A_LINE,
        vertical,
        face: (face < hangul_fonts).then_some(face),
        symbol_font,
    }
}

fn symbol_font(
    ids: &[usize; FONT_SLOTS],
    font_counts: &[usize; FONT_SLOTS],
    faces: &[String],
) -> SymbolFont {
    let mut first = 0usize;
    ids.iter()
        .zip(font_counts)
        .find_map(|(id, count)| {
            let name = (id < count)
                .then(|| faces.get(first.saturating_add(*id)))
                .flatten();
            first = first.saturating_add(*count);
            name.and_then(|name| SymbolFont::named(name))
        })
        .unwrap_or_default()
}

fn para_shape(fields: &mut Fields<'_>) -> ParaShape {
    let attributes = fields.u32();
    fields.seek(30);
    let id = usize::from(fields.u16());
    fields.seek(EXTENDED_LEVEL_AT);
    let extended = fields.u32();
    let mut level = u8::try_from((attributes >> 25) & 7).unwrap_or(0);
    if level == LAST_BASIC_LEVEL
        && let Ok(deeper) = u8::try_from(extended)
        && (FIRST_EXTENDED_LEVEL..=LAST_EXTENDED_LEVEL).contains(&deeper)
    {
        level = deeper;
    }
    let reference = id.checked_sub(1);
    let heading = match (attributes >> 23) & 3 {
        1 => Heading::Outline { level },
        2 => Heading::Number {
            numbering: reference,
            level,
        },
        3 => Heading::Bullet {
            bullet: reference,
            level,
        },
        _ => Heading::None,
    };
    ParaShape {
        heading,
        page_break_before: attributes & (1 << 19) != 0,
    }
}

fn numbering(fields: &mut Fields<'_>) -> Numbering {
    let mut levels = Vec::new();
    for _ in 0..NUMBERING_LEVELS {
        levels.push(number_level(fields));
    }
    let start = u32::from(fields.u16());
    for level in &mut levels {
        level.start = fields.u32();
        if level.start == 0 {
            level.start = start.max(1);
        }
    }
    for _ in 0..EXTENDED_LEVELS {
        if fields.left() < HEAD_SIZE + 2 {
            break;
        }
        levels.push(number_level(fields));
    }
    for level in levels.iter_mut().skip(NUMBERING_LEVELS) {
        let start = fields.u32();
        level.start = if start == 0 { 1 } else { start };
    }
    Numbering { levels }
}

fn number_level(fields: &mut Fields<'_>) -> NumberLevel {
    let attributes = fields.u32();
    fields.skip(HEAD_SIZE - 4);
    NumberLevel {
        format: fields.counted_utf16(),
        number: NumberFormat::from_code((attributes >> 5) & 0xF),
        start: 1,
    }
}

fn bullet(fields: &mut Fields<'_>) -> Bullet {
    fields.skip(HEAD_SIZE);
    let unit = fields.u16();
    Bullet {
        character: char::from_u32(u32::from(unit)).unwrap_or('\u{2022}'),
    }
}

fn style(fields: &mut Fields<'_>) -> Style {
    let name = fields.counted_utf16();
    let english_name = fields.counted_utf16();
    fields.skip(4);
    let para_shape = usize::from(fields.u16());
    let char_shape = usize::from(fields.u16());
    Style {
        name,
        english_name,
        para_shape: Some(para_shape),
        char_shape: Some(char_shape),
    }
}

#[cfg(test)]
#[path = "doc_info.test.rs"]
mod tests;

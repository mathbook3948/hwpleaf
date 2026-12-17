use crate::error::Error;
use crate::hwp5::records::Fields;
use crate::hwp5::records::Records;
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

const ID_MAPPINGS: u16 = 0x11;
const BIN_DATA: u16 = 0x12;
const FACE_NAME: u16 = 0x13;
const CHAR_SHAPE: u16 = 0x15;
const NUMBERING: u16 = 0x17;
const BULLET: u16 = 0x18;
const PARA_SHAPE: u16 = 0x19;
const STYLE: u16 = 0x1A;

const HANGUL_FONT_COUNT: usize = 1;
const NUMBERING_LEVELS: usize = 7;
const EXTENDED_LEVELS: usize = 3;
const HEAD_SIZE: usize = 12;
const STRIKE_NOT_A_LINE: u32 = 15;
const EXTENDED_LEVEL_AT: usize = 54;
const LAST_BASIC_LEVEL: u8 = 6;
const FIRST_EXTENDED_LEVEL: u8 = 7;
const LAST_EXTENDED_LEVEL: u8 = 9;

/// Reads the definitions of the DocInfo stream into a document with no sections.
pub(crate) fn read(records: &Records<'_>) -> Result<Document, Error> {
    let mut document = Document::default();
    let mut hangul_fonts = 0usize;
    let mut faces: Vec<String> = Vec::new();
    let mut face_ids: Vec<usize> = Vec::new();
    for index in 0..records.len() {
        let Some(record) = records.get(index) else {
            continue;
        };
        let mut fields = Fields::new(record.data);
        match record.tag {
            ID_MAPPINGS => {
                fields.skip(4 * HANGUL_FONT_COUNT);
                hangul_fonts = usize::try_from(fields.u32()).unwrap_or(0);
            }
            BIN_DATA => document.bin_items.push(bin_item(&mut fields)),
            FACE_NAME => {
                fields.skip(1);
                faces.push(fields.counted_utf16());
            }
            CHAR_SHAPE => {
                let (shape, face) = char_shape(&mut fields);
                document.char_shapes.push(shape);
                face_ids.push(face);
            }
            NUMBERING => document.numberings.push(numbering(&mut fields)),
            BULLET => document.bullets.push(bullet(&mut fields)),
            PARA_SHAPE => document.para_shapes.push(para_shape(&mut fields)),
            STYLE => document.styles.push(style(&mut fields)),
            _ => {}
        }
    }
    for (shape, face) in document.char_shapes.iter_mut().zip(face_ids) {
        if face < hangul_fonts.min(faces.len())
            && let Some(name) = faces.get(face)
        {
            shape.face = name.clone();
        }
    }
    Ok(document)
}

fn bin_item(fields: &mut Fields<'_>) -> BinItem {
    let attributes = fields.u16();
    match attributes & 0xF {
        0 => {
            let path = fields.counted_utf16();
            BinItem::Link { path }
        }
        2 => BinItem::Storage,
        _ => {
            let id = u32::from(fields.u16());
            let extension = fields.counted_utf16();
            let path = if extension.is_empty() {
                format!("BinData/BIN{id:04X}")
            } else {
                format!("BinData/BIN{id:04X}.{extension}")
            };
            BinItem::Embedded { path }
        }
    }
}

fn char_shape(fields: &mut Fields<'_>) -> (CharShape, usize) {
    let face = usize::from(fields.u16());
    fields.seek(46);
    let attributes = fields.u32();
    let vertical = if attributes & (1 << 15) != 0 {
        Baseline::Superscript
    } else if attributes & (1 << 16) != 0 {
        Baseline::Subscript
    } else {
        Baseline::Normal
    };
    let shape = CharShape {
        italic: attributes & 1 != 0,
        bold: attributes & 2 != 0,
        underline: (attributes >> 2) & 3 == 1,
        strike: (attributes >> 18) & 7 != 0 && (attributes >> 26) & 0xF != STRIKE_NOT_A_LINE,
        vertical,
        face: String::new(),
    };
    (shape, face)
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

fn number_format(code: u32) -> NumberFormat {
    match code {
        1 => NumberFormat::CircledDigit,
        2 => NumberFormat::UpperRoman,
        3 => NumberFormat::LowerRoman,
        4 => NumberFormat::UpperLatin,
        5 => NumberFormat::LowerLatin,
        6 => NumberFormat::CircledUpperLatin,
        7 => NumberFormat::CircledLowerLatin,
        8 => NumberFormat::HangulSyllable,
        9 => NumberFormat::CircledHangulSyllable,
        10 => NumberFormat::HangulJamo,
        11 => NumberFormat::CircledHangulJamo,
        12 => NumberFormat::HangulNumeral,
        13 => NumberFormat::Ideograph,
        14 => NumberFormat::CircledIdeograph,
        _ => NumberFormat::Digit,
    }
}

fn numbering(fields: &mut Fields<'_>) -> Numbering {
    let mut levels = Vec::new();
    for _ in 0..NUMBERING_LEVELS {
        let attributes = fields.u32();
        fields.skip(HEAD_SIZE - 4);
        levels.push(NumberLevel {
            format: fields.counted_utf16(),
            number: number_format((attributes >> 5) & 0xF),
            start: 1,
        });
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
        let attributes = fields.u32();
        fields.skip(HEAD_SIZE - 4);
        levels.push(NumberLevel {
            format: fields.counted_utf16(),
            number: number_format((attributes >> 5) & 0xF),
            start: 1,
        });
    }
    for level in levels.iter_mut().skip(NUMBERING_LEVELS) {
        let start = fields.u32();
        level.start = if start == 0 { 1 } else { start };
    }
    Numbering { levels }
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

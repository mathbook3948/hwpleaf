use super::*;
use crate::fixture::BOLD;
use crate::fixture::ITALIC;
use crate::fixture::STRIKE;
use crate::fixture::SUBSCRIPT;
use crate::fixture::SUPERSCRIPT;
use crate::fixture::Shapes;
use crate::fixture::UNDERLINE;
use crate::fixture::bin_data;
use crate::fixture::bullet;
use crate::fixture::char_shape;
use crate::fixture::doc_info;
use crate::fixture::numbering;
use crate::fixture::para_shape;
use crate::fixture::record;
use crate::fixture::style;
use crate::source::Baseline;
use crate::source::BinItem;
use crate::source::Heading;
use crate::source::NumberFormat;

fn read_shapes(shapes: &Shapes) -> Document {
    let bytes = doc_info(shapes);
    read(&bytes, &mut Budget::unlimited()).0
}

#[test]
fn character_shape_attributes_are_read_from_their_bits() {
    let shapes = Shapes {
        char_shapes: vec![
            char_shape(0),
            char_shape(BOLD | ITALIC),
            char_shape(UNDERLINE),
            char_shape(3 << 2),
            char_shape(STRIKE),
            char_shape(SUPERSCRIPT),
            char_shape(SUBSCRIPT),
        ],
        ..Shapes::default()
    };
    let document = read_shapes(&shapes);
    let shapes = &document.char_shapes;
    assert_eq!(shapes[0], CharShape::default());
    assert!(shapes[1].bold && shapes[1].italic && !shapes[1].underline);
    assert!(shapes[2].underline);
    assert!(!shapes[3].underline);
    assert!(shapes[4].strike);
    assert_eq!(shapes[5].vertical, Baseline::Superscript);
    assert_eq!(shapes[6].vertical, Baseline::Subscript);
}

#[test]
fn a_paragraph_shape_reads_its_heading_type_level_and_reference() {
    let shapes = Shapes {
        para_shapes: vec![
            para_shape(0, 0, 0),
            para_shape(1, 2, 0),
            para_shape(2, 1, 3),
            para_shape(3, 0, 1),
            para_shape(2, 0, 0),
        ],
        ..Shapes::default()
    };
    let document = read_shapes(&shapes);
    let headings: Vec<Heading> = document
        .para_shapes
        .iter()
        .map(|shape| shape.heading)
        .collect();
    assert_eq!(
        headings,
        [
            Heading::None,
            Heading::Outline { level: 2 },
            Heading::Number {
                numbering: Some(2),
                level: 1
            },
            Heading::Bullet {
                bullet: Some(0),
                level: 0
            },
            Heading::Number {
                numbering: None,
                level: 0
            },
        ]
    );
}

#[test]
fn a_numbering_reads_each_level_format_number_format_and_start() {
    let shapes = Shapes {
        numberings: vec![numbering(&[("^1.", 0), ("^2)", 8), ("(^3)", 13)])],
        ..Shapes::default()
    };
    let document = read_shapes(&shapes);
    let levels = &document.numberings[0].levels;
    assert_eq!(levels.len(), 7);
    assert_eq!(levels[0].format, "^1.");
    assert_eq!(levels[1].number, NumberFormat::HangulSyllable);
    assert_eq!(levels[2].number, NumberFormat::Ideograph);
    assert_eq!(levels[2].format, "(^3)");
    assert!(levels.iter().all(|level| level.start == 1));
}

#[test]
fn a_bullet_reads_its_character() {
    let shapes = Shapes {
        bullets: vec![bullet(0x25CF), bullet(0xD800)],
        ..Shapes::default()
    };
    let document = read_shapes(&shapes);
    assert_eq!(document.bullets[0].character, '\u{25CF}');
    assert_eq!(document.bullets[1].character, '\u{2022}');
}

#[test]
fn a_style_reads_its_names_and_shapes() {
    let shapes = Shapes {
        styles: vec![style("\u{AC1C}\u{C694} 1", "Outline 1", 4, 2)],
        ..Shapes::default()
    };
    let document = read_shapes(&shapes);
    let style = &document.styles[0];
    assert_eq!(style.name, "\u{AC1C}\u{C694} 1");
    assert_eq!(style.english_name, "Outline 1");
    assert_eq!((style.para_shape, style.char_shape), (Some(4), Some(2)));
}

#[test]
fn binary_items_are_embedded_linked_or_storages() {
    let shapes = Shapes {
        bin_data: vec![bin_data("png", 3)],
        ..Shapes::default()
    };
    let mut link = 0u16.to_le_bytes().to_vec();
    link.extend(crate::fixture::utf16("\u{0}").iter().take(0));
    link.extend(4u16.to_le_bytes());
    link.extend(crate::fixture::utf16("a/bc"));
    let mut bytes = doc_info(&shapes);
    bytes.extend(record(0x12, 1, &link));
    let mut storage = 2u16.to_le_bytes().to_vec();
    storage.extend(7u16.to_le_bytes());
    bytes.extend(record(0x12, 1, &storage));
    let (document, _) = read(&bytes, &mut Budget::unlimited());
    assert_eq!(
        document.bin_items,
        [
            BinItem::Embedded {
                path: "BinData/BIN0003.png".to_string()
            },
            BinItem::Link {
                path: "a/bc".to_string()
            },
            BinItem::Storage {
                path: "BinData/BIN0007.OLE".to_string(),
                chart: None
            },
        ]
    );
}

#[test]
fn records_from_older_versions_with_missing_fields_read_with_defaults() {
    let mut bytes = Vec::new();
    for tag in [0x11, 0x12, 0x13, 0x15, 0x17, 0x18, 0x19, 0x1A] {
        bytes.extend(record(tag, 1, &[]));
    }
    bytes.extend(record(0x15, 1, &[1, 0]));
    bytes.extend(record(0x17, 1, &[0; 20]));
    let (document, _) = read(&bytes, &mut Budget::unlimited());
    assert_eq!(document.char_shapes.len(), 2);
    assert_eq!(document.numberings.len(), 2);
    assert_eq!(document.para_shapes.len(), 1);
    assert_eq!(document.styles.len(), 1);
    assert_eq!(document.bullets.len(), 1);
    assert_eq!(document.bin_items.len(), 1);
}

#[test]
fn the_hangul_face_name_of_a_character_shape_is_kept() {
    let mut info = Vec::new();
    let mut mappings = vec![0u8; 8];
    mappings[4..8].copy_from_slice(&2u32.to_le_bytes());
    info.extend(record(0x11, 0, &mappings));
    for name in ["Batang", "Gulim", "Arial"] {
        let mut face = vec![0u8];
        face.extend((name.len() as u16).to_le_bytes());
        face.extend(crate::fixture::utf16(name));
        info.extend(record(0x13, 1, &face));
    }
    let mut shape = char_shape(0);
    shape[0] = 1;
    info.extend(record(0x15, 1, &shape));
    let mut other = char_shape(0);
    other[0] = 2;
    info.extend(record(0x15, 1, &other));
    let (document, _) = read(&info, &mut Budget::unlimited());
    let name = |shape: usize| {
        document.char_shapes[shape]
            .face
            .and_then(|face| document.faces.get(face))
            .map(String::as_str)
    };
    assert_eq!(name(0), Some("Gulim"));
    assert_eq!(name(1), None);
}

#[test]
fn a_strikethrough_whose_line_shape_is_three_dimensional_is_no_strikethrough() {
    let shapes = Shapes {
        char_shapes: vec![
            char_shape(STRIKE | (15 << 26)),
            char_shape(STRIKE | (7 << 26)),
        ],
        ..Shapes::default()
    };
    let document = read_shapes(&shapes);
    assert!(!document.char_shapes[0].strike);
    assert!(document.char_shapes[1].strike);
}

#[test]
fn a_paragraph_shape_past_level_7_takes_its_level_from_the_extended_field() {
    let deeper = |level: u32, extended: u32| {
        let mut data = para_shape(1, level, 0);
        data.extend(extended.to_le_bytes());
        data
    };
    let shapes = Shapes {
        para_shapes: vec![deeper(6, 8), deeper(6, 0), deeper(3, 8), deeper(6, 10)],
        ..Shapes::default()
    };
    let levels: Vec<Heading> = read_shapes(&shapes)
        .para_shapes
        .iter()
        .map(|shape| shape.heading)
        .collect();
    assert_eq!(
        levels,
        [
            Heading::Outline { level: 8 },
            Heading::Outline { level: 6 },
            Heading::Outline { level: 3 },
            Heading::Outline { level: 6 },
        ]
    );
}

#[test]
fn the_first_symbol_font_among_the_language_slots_of_a_character_shape_is_kept() {
    let mut info = Vec::new();
    let mut mappings = vec![0u8; 32];
    for (slot, count) in [(1, 1u32), (2, 2), (6, 1)] {
        mappings[slot * 4..slot * 4 + 4].copy_from_slice(&count.to_le_bytes());
    }
    info.extend(record(0x11, 0, &mappings));
    for name in ["Batang", "Arial", "Symbol", "Wingdings 2"] {
        let mut face = vec![0u8];
        face.extend((name.len() as u16).to_le_bytes());
        face.extend(crate::fixture::utf16(name));
        info.extend(record(0x13, 1, &face));
    }
    let with_slots = |latin: u8, symbol: u8| {
        let mut shape = char_shape(0);
        shape[2] = latin;
        shape[10] = symbol;
        shape
    };
    info.extend(record(0x15, 1, &with_slots(0, 0)));
    info.extend(record(0x15, 1, &with_slots(1, 0)));
    info.extend(record(0x15, 1, &with_slots(0, 5)));
    let (document, _) = read(&info, &mut Budget::unlimited());
    let fonts: Vec<SymbolFont> = document
        .char_shapes
        .iter()
        .map(|shape| shape.symbol_font)
        .collect();
    assert_eq!(
        fonts,
        [SymbolFont::Other, SymbolFont::Symbol, SymbolFont::Wingdings]
    );
}

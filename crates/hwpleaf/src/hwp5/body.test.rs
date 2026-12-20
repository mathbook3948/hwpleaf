use super::*;
use crate::fixture::Cell as FixtureCell;
use crate::fixture::Para;
use crate::fixture::record;
use crate::source::Control;
use crate::source::Frame;
use crate::source::Inline;

fn read(bytes: &[u8]) -> Section {
    read_section(bytes, 64, &mut Budget::unlimited()).0
}

fn texts(paragraph: &Paragraph) -> Vec<(String, usize)> {
    paragraph
        .content
        .iter()
        .filter_map(|inline| match inline {
            Inline::Text { text, char_shape } => Some((text.clone(), *char_shape)),
            _ => None,
        })
        .collect()
}

#[test]
fn text_is_split_where_the_character_shape_changes() {
    let para = Para::new()
        .run(4)
        .text("ab")
        .run(5)
        .text("cd")
        .run(4)
        .text("e");
    let section = read(&para.bytes(0));
    assert_eq!(
        texts(&section.paragraphs[0]),
        [("ab".into(), 4), ("cd".into(), 5), ("e".into(), 4)]
    );
}

#[test]
fn run_positions_count_the_units_of_controls() {
    let para = Para::new()
        .run(0)
        .text("a")
        .inline_control(9)
        .run(2)
        .text("b");
    let section = read(&para.bytes(0));
    assert_eq!(
        texts(&section.paragraphs[0]),
        [("a".into(), 0), ("b".into(), 2)]
    );
    assert!(matches!(section.paragraphs[0].content[1], Inline::Tab));
}

#[test]
fn runs_given_out_of_order_are_sorted_by_position() {
    let data = [
        [7u32.to_le_bytes(), 2u32.to_le_bytes()].concat(),
        [0u32.to_le_bytes(), 1u32.to_le_bytes()].concat(),
    ]
    .concat();
    assert_eq!(char_shape_runs(&data), [(0, 1), (7, 2)]);
}

#[test]
fn control_characters_become_line_breaks_spaces_and_hyphens() {
    let para = Para::new()
        .text("a")
        .unit(10)
        .text("b")
        .unit(30)
        .text("c")
        .unit(24)
        .text("d")
        .unit(0)
        .unit(27);
    let section = read(&para.bytes(0));
    let content = &section.paragraphs[0].content;
    assert_eq!(content.len(), 3);
    assert!(matches!(&content[0], Inline::Text { text, .. } if text == "a"));
    assert!(matches!(content[1], Inline::LineBreak));
    assert!(matches!(&content[2], Inline::Text { text, .. } if text == "b c-d"));
}

#[test]
fn a_surrogate_pair_is_one_character() {
    let para = Para::new().unit(0xD83D).unit(0xDE00);
    let section = read(&para.bytes(0));
    assert_eq!(texts(&section.paragraphs[0])[0].0, "\u{1F600}");
}

#[test]
fn the_header_gives_the_shape_style_and_breaks() {
    let para = Para::new().shape(7).style(3).divide(0x0C).text("x");
    let section = read(&para.bytes(0));
    let paragraph = &section.paragraphs[0];
    assert_eq!((paragraph.para_shape, paragraph.style), (7, 3));
    assert!(paragraph.page_break && paragraph.column_break);
    let plain = read(&Para::new().text("y").bytes(0));
    assert!(!plain.paragraphs[0].page_break && !plain.paragraphs[0].column_break);
}

#[test]
fn controls_are_paired_with_their_records_by_id() {
    let first = crate::fixture::note(1, b"fn  ", &[Para::new().text("one")]);
    let second = crate::fixture::note(1, b"en  ", &[Para::new().text("two")]);
    let para = Para::new()
        .control(17, b"en  ", second)
        .control(17, b"fn  ", first);
    let section = read(&para.bytes(0));
    let kinds: Vec<NoteKind> = section.paragraphs[0]
        .content
        .iter()
        .filter_map(|inline| match inline {
            Inline::Control(control) => match &**control {
                Control::Note { kind, .. } => Some(*kind),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(kinds, [NoteKind::Endnote, NoteKind::Footnote]);
}

#[test]
fn a_control_with_no_record_is_dropped() {
    let mut para = Para::new().text("a").control(17, b"fn  ", Vec::new());
    para = para.text("b");
    let section = read(&para.bytes(0));
    assert_eq!(texts(&section.paragraphs[0]).len(), 2);
    assert_eq!(section.paragraphs[0].content.len(), 2);
}

#[test]
fn an_unknown_control_is_skipped() {
    let unknown = crate::fixture::control_header(1, b"zzzz", &[1, 2, 3]);
    let para = Para::new().control(11, b"zzzz", unknown).text("kept");
    let section = read(&para.bytes(0));
    assert_eq!(texts(&section.paragraphs[0])[0].0, "kept");
}

#[test]
fn a_section_definition_gives_the_outline_numbering_and_the_first_page_number() {
    let para = Para::new().control(2, b"secd", crate::fixture::section_definition(1, 3, 5));
    let section = read(&para.bytes(0));
    assert_eq!(section.outline_numbering, Some(2));
    assert_eq!(section.page_start, Some(5));
    let none = read(
        &Para::new()
            .control(2, b"secd", crate::fixture::section_definition(1, 0, 0))
            .bytes(0),
    );
    assert_eq!((none.outline_numbering, none.page_start), (None, None));
}

fn only_table(section: &Section) -> &crate::source::Table {
    match &section.paragraphs[0].content[0] {
        Inline::Control(control) => match &**control {
            Control::Table(table) => table,
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_table_gives_its_cells_with_addresses_spans_and_paragraphs() {
    let cells = vec![
        crate::fixture::cell(0, 0, "a").span(2, 1),
        crate::fixture::cell(0, 1, "b"),
        FixtureCell {
            row: 1,
            col: 1,
            row_span: 1,
            col_span: 3,
            header: false,
            height: 0,
            margins: None,
            paras: vec![Para::new().text("c"), Para::new().text("d")],
        },
    ];
    let para = Para::new().control(11, b"tbl ", crate::fixture::table(1, 2, 4, &cells, &[]));
    let section = read(&para.bytes(0));
    let table = only_table(&section);
    assert_eq!((table.rows, table.cols), (2, 4));
    assert_eq!(table.cells.len(), 3);
    assert_eq!((table.cells[0].row_span, table.cells[0].col_span), (2, 1));
    assert_eq!(
        (
            table.cells[2].row,
            table.cells[2].col,
            table.cells[2].col_span
        ),
        (1, 1, 3)
    );
    assert_eq!(table.cells[2].paragraphs.len(), 2);
}

#[test]
fn a_cell_whose_paragraphs_are_children_of_its_list_header_reads_the_same() {
    let mut out = crate::fixture::control_header(1, b"tbl ", &crate::fixture::common(""));
    out.extend(record(0x4D, 2, &[0, 0, 0, 0, 1, 0, 1, 0]));
    let mut tail = Vec::new();
    tail.extend([0u8; 8]);
    out.extend(crate::fixture::list_header(2, 1, &tail[..0]));
    out.extend(crate::fixture::paragraphs(3, &[Para::new().text("nested")]));
    let para = Para::new().control(11, b"tbl ", out);
    let section = read(&para.bytes(0));
    let table = only_table(&section);
    assert_eq!(table.cells[0].paragraphs.len(), 1);
    assert_eq!(table.cells[0].col_span, 1);
}

#[test]
fn a_cell_list_header_with_a_lying_paragraph_count_reads_what_is_there() {
    let mut out = crate::fixture::control_header(1, b"tbl ", &crate::fixture::common(""));
    out.extend(record(0x4D, 2, &[0, 0, 0, 0, 1, 0, 1, 0]));
    out.extend(crate::fixture::list_header(2, 60000, &[]));
    out.extend(crate::fixture::paragraphs(2, &[Para::new().text("only")]));
    let para = Para::new().control(11, b"tbl ", out);
    let section = read(&para.bytes(0));
    assert_eq!(only_table(&section).cells[0].paragraphs.len(), 1);
}

#[test]
fn a_hyperlink_field_gives_its_target_without_the_escapes_and_options() {
    let command = "http\\://a.b/c\\;d;1;0;0;";
    let para = Para::new()
        .control(3, b"%hlk", crate::fixture::field(1, b"%hlk", command))
        .field_end();
    let section = read(&para.bytes(0));
    match &section.paragraphs[0].content[0] {
        Inline::Control(control) => match &**control {
            Control::FieldBegin(field) => assert_eq!(
                field.kind,
                FieldKind::Hyperlink {
                    target: "http://a.b/c;d".to_string()
                }
            ),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        &section.paragraphs[0].content[1],
        Inline::Control(control) if **control == Control::FieldEnd
    ));
}

#[test]
fn a_bookmark_gives_its_name_from_the_parameter_set() {
    let para = Para::new().control(22, b"bokm", crate::fixture::bookmark(1, "name1"));
    let section = read(&para.bytes(0));
    assert!(matches!(
        &section.paragraphs[0].content[0],
        Inline::Control(control) if **control == Control::Bookmark("name1".to_string())
    ));
}

#[test]
fn a_picture_gives_its_binary_item_and_description() {
    let para = Para::new().control(11, b"gso ", crate::fixture::picture(1, "alt", 4, &[]));
    let section = read(&para.bytes(0));
    let Inline::Control(control) = &section.paragraphs[0].content[0] else {
        panic!();
    };
    let Control::Shape(shape) = &**control else {
        panic!();
    };
    assert_eq!(shape.kind, ShapeKind::Picture { bin_item: Some(3) });
    assert_eq!(shape.description, "alt");
}

#[test]
fn an_equation_gives_its_script() {
    let para = Para::new().control(11, b"eqed", crate::fixture::equation(1, "a over b"));
    let section = read(&para.bytes(0));
    let Inline::Control(control) = &section.paragraphs[0].content[0] else {
        panic!();
    };
    assert!(matches!(&**control, Control::Equation { script, .. } if script == "a over b"));
}

#[test]
fn nesting_past_the_depth_limit_is_dropped_without_recursing() {
    let mut inner = Para::new().text("deep");
    for _ in 0..40 {
        let cells = vec![FixtureCell {
            row: 0,
            col: 0,
            row_span: 1,
            col_span: 1,
            header: false,
            height: 0,
            margins: None,
            paras: vec![inner],
        }];
        inner = Para::new().control(11, b"tbl ", crate::fixture::table(1, 1, 1, &cells, &[]));
    }
    let bytes = inner.bytes(0);
    let (section, _, _) = read_section(&bytes, 8, &mut Budget::unlimited());
    assert_eq!(section.paragraphs.len(), 1);
}

#[test]
fn ruby_and_overlap_controls_give_their_texts() {
    let para = Para::new()
        .control(23, b"tdut", crate::fixture::ruby(1, "main", "sub"))
        .control(23, b"tcps", crate::fixture::overlap(1, "\u{25EF}ab", 1));
    let section = read(&para.bytes(0));
    let controls: Vec<&Control> = section.paragraphs[0]
        .content
        .iter()
        .filter_map(|inline| match inline {
            Inline::Control(control) => Some(&**control),
            _ => None,
        })
        .collect();
    assert_eq!(
        controls,
        [
            &Control::Ruby {
                base: "main".into(),
                reading: "sub".into()
            },
            &Control::Overlap {
                text: "ab".into(),
                frame: Frame::Circle
            }
        ]
    );
}

fn smallest_limit_that_reads(bytes: &[u8]) -> u64 {
    let reads = |limit: u64| {
        let mut budget = Budget::new(&crate::limits::Limits {
            max_records: u64::MAX,
            max_memory_bytes: limit,
            ..crate::limits::Limits::default()
        });
        read_section(bytes, 64, &mut budget);
        budget.alive()
    };
    let (mut low, mut high) = (0u64, 1u64 << 24);
    while low < high {
        let middle = low + (high - low) / 2;
        if reads(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

#[test]
fn a_control_name_is_charged_once() {
    let with_name = |length: usize| {
        let name = "n".repeat(length);
        let para = Para::new().control(22, b"bokm", crate::fixture::bookmark(1, &name));
        smallest_limit_that_reads(&para.bytes(0))
    };
    let grown = with_name(16_000) - with_name(8_000);
    assert_eq!(grown, 8_000);
}

#[test]
fn controls_without_a_place_in_the_text_are_charged_their_names() {
    let with_names = |length: usize| {
        let name = "n".repeat(length);
        let para = (0..50).fold(Para::new(), |para, _| {
            para.control(22, b"xxxx", crate::fixture::bookmark(1, &name))
        });
        smallest_limit_that_reads(&para.bytes(0))
    };
    let grown = with_names(2_000) - with_names(1_000);
    assert_eq!(grown, 50 * 1_000);
}

#[test]
fn master_pages_come_from_the_section_definition_flags_and_the_lists_after_the_body() {
    let even = [Para::new().text("even")];
    let odd = [Para::new().text("odd")];
    let secd = crate::fixture::section_with_master_pages(1, (1 << 30) | (1 << 31), &[&even, &odd]);
    let para = Para::new()
        .control(2, b"secd", secd)
        .records(crate::fixture::extended_master_page(
            1,
            3,
            &[Para::new().text("last")],
        ))
        .records(crate::fixture::extended_master_page(
            1,
            5,
            &[Para::new().text("second")],
        ))
        .text("body");
    let (section, _, masters) = read_section(&para.bytes(0), 64, &mut Budget::unlimited());
    let pages: Vec<MasterPages> = masters.iter().map(|master| master.pages).collect();
    assert_eq!(
        pages,
        [
            MasterPages::Even,
            MasterPages::Odd,
            MasterPages::Last,
            MasterPages::Page(2)
        ]
    );
    let words: Vec<String> = masters
        .iter()
        .map(|master| texts(&master.paragraphs[0])[0].0.clone())
        .collect();
    assert_eq!(words, ["even", "odd", "last", "second"]);
    assert_eq!(texts(&section.paragraphs[0])[0].0, "body");
}

#[test]
fn a_master_page_list_without_its_flag_is_not_a_master_page() {
    let list = [Para::new().text("stray")];
    let secd = crate::fixture::section_with_master_pages(1, 0, &[&list]);
    let para = Para::new().control(2, b"secd", secd).text("body");
    let (_, _, masters) = read_section(&para.bytes(0), 64, &mut Budget::unlimited());
    assert!(masters.is_empty());
}

#[test]
fn finished_lists_hold_no_room_beyond_their_items() {
    let cells = vec![
        crate::fixture::cell(0, 0, "a"),
        crate::fixture::cell(0, 1, "b"),
        crate::fixture::cell(1, 0, "c"),
    ];
    let para = Para::new().control(11, b"tbl ", crate::fixture::table(1, 2, 2, &cells, &[]));
    let section = read(&para.bytes(0));
    let table = only_table(&section);
    assert_eq!(table.cells.capacity(), table.cells.len());
    for cell in &table.cells {
        assert_eq!(cell.paragraphs.capacity(), cell.paragraphs.len());
        for paragraph in &cell.paragraphs {
            assert_eq!(paragraph.content.capacity(), paragraph.content.len());
        }
    }
}

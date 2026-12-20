use crate::Options;
use crate::fixture::Cell;
use crate::fixture::Para;
use crate::fixture::Shapes;
use crate::fixture::control_header;
use crate::fixture::hwp;
use crate::fixture::list_header;
use crate::fixture::paragraphs;
use crate::fixture::record;
use crate::fixture::table;
use crate::work::measure_file;

fn file_of(section: Vec<u8>) -> Vec<u8> {
    hwp(&Shapes::plain(), &[section])
}

fn assert_linear(build: impl Fn(usize) -> Vec<u8>) {
    crate::work::assert_files_linear(|n| file_of(build(n)));
}

fn distribution_file_of(section: Vec<u8>) -> Vec<u8> {
    crate::fixture::hwp_with(
        (1 << 2) | 1,
        &crate::fixture::doc_info(&Shapes::plain()),
        &[section],
    )
}

fn one_table(rows: u16, cols: u16, cells: &[Cell]) -> Vec<u8> {
    let para = Para::new().control(11, b"tbl ", table(1, rows, cols, cells, &[]));
    paragraphs(0, &[para])
}

fn cell_at(row: u16, col: u16, row_span: u16, col_span: u16) -> Cell {
    crate::fixture::cell(row, col, "x").span(row_span, col_span)
}

#[test]
fn many_paragraphs_cost_work_in_proportion() {
    assert_linear(|n| {
        let many: Vec<Para> = (0..n * 10)
            .map(|k| Para::new().text(&format!("p{k}")))
            .collect();
        paragraphs(0, &many)
    });
}

#[test]
fn a_record_size_that_lies_ends_the_stream_at_that_record() {
    assert_linear(|n| {
        let many: Vec<Para> = (0..n).map(|k| Para::new().text(&format!("p{k}"))).collect();
        let mut bytes = paragraphs(0, &many);
        for _ in 0..n {
            bytes.extend((0x42u32 | (0xFFFu32 << 20)).to_le_bytes());
            bytes.extend(u32::MAX.to_le_bytes());
            bytes.extend([1, 2, 3]);
        }
        bytes
    });
}

#[test]
fn a_table_that_claims_65535_rows_and_columns_costs_only_its_cells() {
    assert_linear(|n| {
        let cells: Vec<Cell> = (0..n)
            .map(|k| cell_at(u16::try_from(k).unwrap(), 0, 1, 1))
            .collect();
        one_table(65535, 65535, &cells)
    });
}

#[test]
fn cells_far_apart_in_the_grid_do_not_make_empty_rows() {
    let cells = vec![
        cell_at(0, 0, 1, 1),
        cell_at(0, 1, 1, 1),
        cell_at(60000, 0, 1, 1),
    ];
    let file = file_of(one_table(65535, 65535, &cells));
    let text = crate::to_markdown(&file).unwrap();
    assert_eq!(text, "| x | x |\n| --- | --- |\n| x |\n");
}

#[test]
fn a_cell_with_a_huge_span_costs_only_its_rows() {
    assert_linear(|n| {
        let cells: Vec<Cell> = (0..n)
            .map(|k| cell_at(u16::try_from(k).unwrap(), 0, 65535, 65535))
            .collect();
        one_table(65535, 65535, &cells)
    });
}

#[test]
fn a_huge_row_span_is_cut_to_the_rows_that_exist() {
    let cells = vec![
        cell_at(0, 0, 65535, 1),
        cell_at(0, 1, 1, 1),
        cell_at(1, 1, 1, 1),
    ];
    let file = file_of(one_table(2, 2, &cells));
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "| x | x |\n| --- | --- |\n| x | x |\n"
    );
}

#[test]
fn a_row_of_thousands_of_cells_is_cut_to_the_column_limit() {
    assert_linear(|n| {
        let cells: Vec<Cell> = (0..n * 40)
            .map(|k| cell_at(0, u16::try_from(k).unwrap(), 1, 1))
            .collect();
        one_table(1, 65535, &cells)
    });
}

#[test]
fn controls_without_records_cost_work_in_proportion() {
    assert_linear(|n| {
        let mut para = Para::new();
        for _ in 0..n * 20 {
            para = para.inline_control(9).unit(17);
        }
        paragraphs(0, &[para])
    });
}

#[test]
fn many_controls_with_mismatched_ids_cost_work_in_proportion() {
    assert_linear(|n| {
        let mut para = Para::new();
        for k in 0..n * 5 {
            let name: &[u8; 4] = if k % 2 == 0 { b"fn  " } else { b"en  " };
            para = para.control(17, name, control_header(1, b"zzzz", &[]));
        }
        paragraphs(0, &[para])
    });
}

fn nested_notes(depth: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for step in 0..depth {
        let base = u16::try_from(step * 3).unwrap();
        bytes.extend(record(0x42, base, &[0u8; 24]));
        bytes.extend(record(
            0x43,
            base + 1,
            &[
                b'x', 0, 0x11, 0, 0x20, 0x20, 0x6E, 0x66, 0, 0, 0, 0, 0, 0, 0x11, 0,
            ],
        ));
        bytes.extend(control_header(base + 1, b"fn  ", &[0u8; 12]));
        bytes.extend(list_header(base + 2, 1, &[]));
    }
    bytes
}

#[test]
fn deeply_nested_lists_are_cut_at_the_depth_limit_and_cost_work_in_proportion() {
    let (small_work, _) = measure_file(&file_of(nested_notes(60)));
    let (large_work, _) = measure_file(&file_of(nested_notes(240)));
    assert!(
        large_work <= 5 * small_work + 4096,
        "{small_work} {large_work}"
    );
    let text = crate::to_markdown(&file_of(nested_notes(240))).unwrap();
    assert!(text.contains("[^1]:"));
    assert!(text.contains("[^64]:"));
    assert!(!text.contains("[^100]:"));
}

#[test]
fn a_depth_limit_set_far_above_what_records_can_nest_does_not_overflow() {
    let limits = crate::Limits {
        max_depth: usize::MAX,
        ..crate::Limits::default()
    };
    let file = file_of(nested_notes(300));
    assert!(crate::to_markdown_with(&file, &Options::default().limits(limits)).is_ok());
}

#[test]
fn nested_tables_cost_work_in_proportion_and_stop_at_the_limit() {
    fn build(depth: usize) -> Vec<u8> {
        let mut inner = Para::new().text("core");
        for _ in 0..depth {
            let cells = vec![cell_at(0, 0, 1, 1).paras(vec![inner])];
            inner = Para::new().control(11, b"tbl ", table(1, 1, 1, &cells, &[]));
        }
        paragraphs(0, &[inner])
    }
    let (small_work, _) = measure_file(&file_of(build(30)));
    let (large_work, _) = measure_file(&file_of(build(120)));
    assert!(
        large_work <= 5 * small_work + 4096,
        "{small_work} {large_work}"
    );
}

#[test]
fn a_long_style_name_costs_work_once_whatever_the_paragraphs_that_use_it() {
    fn build(count: usize) -> Vec<u8> {
        let mut shapes = Shapes::plain();
        shapes.styles = vec![crate::fixture::style(
            &format!("\u{AC1C}\u{C694} {}", "0".repeat(3000)),
            "",
            0,
            0,
        )];
        let mut section = Vec::new();
        for _ in 0..count {
            section.extend(Para::new().text("x").bytes(0));
        }
        hwp(&shapes, &[section])
    }
    let (small_work, _) = measure_file(&build(50));
    let (large_work, _) = measure_file(&build(200));
    assert!(
        large_work <= 5 * small_work + 4096,
        "{small_work} {large_work}"
    );
    assert!(small_work < 20_000, "{small_work}");
}

#[test]
fn empty_records_cost_work_in_proportion_and_no_memory_in_the_index() {
    assert_linear(|n| vec![0u8; n * 400]);
}

#[test]
fn many_text_runs_after_many_open_fields_cost_work_in_proportion() {
    assert_linear(|n| {
        let mut para = Para::new();
        for _ in 0..n {
            para = para
                .control(3, b"%hlk", crate::fixture::field(1, b"%hlk", "a"))
                .text("t");
        }
        paragraphs(0, &[para])
    });
}

#[test]
fn a_distribution_document_costs_work_in_proportion() {
    let build = |n: usize| {
        let many: Vec<Para> = (0..n * 10)
            .map(|k| Para::new().text(&format!("p{k}")))
            .collect();
        distribution_file_of(paragraphs(0, &many))
    };
    let (small_work, small_len) = measure_file(&build(50));
    let (large_work, large_len) = measure_file(&build(200));
    assert!(small_work > 0 && small_len > 0);
    assert!(
        large_work <= 5 * small_work + 4096,
        "work {small_work} then {large_work}"
    );
    assert!(large_len <= 5 * small_len + 4096);
}

#[test]
fn a_footer_on_every_page_costs_work_in_proportion() {
    assert_linear(|n| {
        let footer: Vec<Para> = (0..40)
            .map(|at| Para::new().text(&format!("footer line {at}")))
            .collect();
        let mut pages = vec![
            Para::new()
                .page_start()
                .control(16, b"foot", crate::fixture::note(1, b"foot", &footer))
                .text("first"),
        ];
        pages.extend((0..n * 40).map(|_| Para::new().page_start().text("page")));
        paragraphs(0, &pages)
    });
}

#[test]
fn a_footer_of_hollow_paragraphs_costs_work_in_proportion_to_its_pages_and_its_size() {
    assert_linear(|n| {
        let mut footer: Vec<Para> = (0..n * 40).map(|_| Para::new().text(" ")).collect();
        footer.push(Para::new().text("x"));
        let mut pages = vec![
            Para::new()
                .page_start()
                .control(16, b"foot", crate::fixture::note(1, b"foot", &footer))
                .text("first"),
        ];
        pages.extend((0..n * 40).map(|_| Para::new().page_start().text("p")));
        paragraphs(0, &pages)
    });
}

#[test]
fn many_headers_cost_work_in_proportion() {
    assert_linear(|n| {
        let header = crate::fixture::note(1, b"head", &[Para::new().text("head")]);
        let many: Vec<Para> = (0..n * 10)
            .map(|_| Para::new().control(16, b"head", header.clone()).text("x"))
            .collect();
        paragraphs(0, &many)
    });
}

#[test]
fn a_tall_table_on_a_tiny_page_passes_no_more_pages_than_its_lines() {
    let build = |n: usize| {
        let cells: Vec<Cell> = (0..u16::try_from(n).unwrap())
            .map(|row| crate::fixture::cell(row, 0, "x").height(u32::MAX >> 1))
            .collect();
        paragraphs(
            0,
            &[
                Para::new().control(2, b"secd", crate::fixture::section_with_paper(1, 1, 0, 0)),
                Para::new().lines(&[(0, 0)]).control(
                    11,
                    b"tbl ",
                    crate::fixture::split_table(1, u16::try_from(n).unwrap(), &cells, 1),
                ),
            ],
        )
    };
    assert_linear(build);
    let text = crate::to_markdown(&file_of(build(200))).unwrap();
    assert!(text.matches("<!-- page").count() <= 201);
}

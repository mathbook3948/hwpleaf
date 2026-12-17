#[allow(
    dead_code,
    reason = "the unit tests share this fixture and this test uses part of it"
)]
#[path = "../src/fixture.rs"]
mod fixture;

use std::sync::Mutex;
use std::sync::PoisonError;

use fixture::Cell;
use fixture::Para;
use fixture::Shapes;
use fixture::char_shape;
use fixture::control_header;
use fixture::doc_info;
use fixture::hwp_with;
use fixture::paragraphs;
use fixture::record;
use fixture::table;
use hwpleaf::ErrorKind;
use hwpleaf::Limits;
use hwpleaf::Options;
use hwpleaf::to_markdown;
use peak_alloc::PeakAlloc;

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc;

static SERIAL: Mutex<()> = Mutex::new(());

const LIMIT: u64 = 16 * 1024 * 1024;
const SMALL_LIMIT: u64 = 256 * 1024;
const COUNT: usize = 20_000;

struct Built {
    info: Vec<u8>,
    section: Vec<u8>,
}

impl Built {
    fn file(&self) -> Vec<u8> {
        hwp_with(0, &self.info, std::slice::from_ref(&self.section))
    }

    fn streams(&self) -> usize {
        self.info.len() + self.section.len()
    }
}

fn plain(section: Vec<u8>) -> Built {
    Built {
        info: doc_info(&Shapes::plain()),
        section,
    }
}

fn with_last_paragraph(mut section: Vec<u8>) -> Vec<u8> {
    section.extend(paragraphs(0, &[Para::new().text("end")]));
    section
}

fn zero_records(count: usize) -> Built {
    plain(with_last_paragraph(vec![0u8; count * 4]))
}

fn empty_paragraphs(count: usize) -> Built {
    plain(with_last_paragraph(record(0x42, 0, &[]).repeat(count)))
}

fn one_character_runs(count: usize) -> Built {
    let mut para = Para::new();
    for at in 0..5000 {
        para = para.run(at % 2).text("x");
    }
    let mut shapes = Shapes::plain();
    shapes.char_shapes = vec![char_shape(0), char_shape(2)];
    let many = vec![para; count.div_ceil(5000)];
    Built {
        info: doc_info(&shapes),
        section: paragraphs(0, &many),
    }
}

fn many_cells(count: usize) -> Built {
    let cells: Vec<Cell> = (0..count)
        .map(|at| fixture::cell(u16::try_from(at % 60_000).unwrap(), 0, "x"))
        .collect();
    let para = Para::new().control(11, b"tbl ", table(1, 60_000, 1, &cells, &[]));
    plain(paragraphs(0, &[para]))
}

fn spanning_labels(count: usize) -> Built {
    let rows = u16::try_from(count).unwrap();
    let mut cells: Vec<Cell> = (0..rows).map(|at| fixture::cell(at, rows, "x")).collect();
    for column in 0..rows {
        cells.push(fixture::cell(0, column, "L").span(rows, 1));
    }
    let para = Para::new().control(11, b"tbl ", table(1, rows, rows, &cells, &[]));
    plain(paragraphs(0, &[para]))
}

fn unclaimed_controls(count: usize) -> Built {
    let mut section = Para::new().text("x").bytes(0);
    for _ in 0..count {
        section.extend(control_header(1, b"tbl ", &[]));
    }
    plain(section)
}

fn many_shapes(count: usize) -> Built {
    let mut info = doc_info(&Shapes::plain());
    let name = "n".repeat(30_000);
    let mut face = vec![0u8];
    face.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
    face.extend(fixture::utf16(&name));
    info.extend(record(0x13, 1, &face));
    info.extend(record(0x15, 1, &[]).repeat(count));
    Built {
        info,
        section: paragraphs(0, &[Para::new().text("x")]),
    }
}

fn long_style_names(count: usize) -> Built {
    let mut shapes = Shapes::plain();
    shapes.styles = vec![fixture::style(
        &format!("\u{AC1C}\u{C694} {}", "0".repeat(30_000)),
        "",
        0,
        0,
    )];
    Built {
        info: doc_info(&shapes),
        section: record(0x42, 0, &[0u8; 12]).repeat(count),
    }
}

fn run(built: &Built, limit: u64) -> (Result<String, hwpleaf::Error>, usize) {
    let file = built.file();
    let mut limits = Limits::default();
    limits.max_memory_bytes = limit;
    let options = Options::default().limits(limits);
    ALLOCATOR.reset_peak_usage();
    let before = ALLOCATOR.current_usage();
    let result = hwpleaf::to_markdown_with(&file, &options);
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    (result, peak.saturating_sub(built.streams()))
}

fn assert_bounded(name: &str, build: fn(usize) -> Built, limit: u64, first: usize) {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let mut failed = false;
    for count in [first, 4 * first, 16 * first] {
        let built = build(count);
        let (result, spent) = run(&built, limit);
        eprintln!(
            "{name} x{count}: {} bytes of streams, spent {spent}, {}",
            built.streams(),
            match &result {
                Ok(text) => format!("ok {} chars", text.len()),
                Err(error) => format!("{:?}", error.kind()),
            }
        );
        match result {
            Ok(_) => assert!(
                !failed,
                "{name}: a larger file read after a smaller one failed"
            ),
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::LimitExceeded, "{name}");
                failed = true;
            }
        }
        assert!(
            spent as u64 <= limit,
            "{name} x{count}: {spent} bytes beyond the streams, limit {limit}"
        );
    }
}

#[test]
fn empty_records_cost_no_memory() {
    assert_bounded("zero records", zero_records, 64 * 1024, COUNT);
}

#[test]
fn empty_paragraphs_stay_within_the_limit() {
    assert_bounded("empty paragraphs", empty_paragraphs, LIMIT, COUNT);
}

#[test]
fn text_runs_stay_within_the_limit() {
    assert_bounded("one character runs", one_character_runs, LIMIT, COUNT);
}

#[test]
fn table_cells_stay_within_the_limit() {
    assert_bounded("cells", many_cells, LIMIT, 2_500);
}

#[test]
fn spanning_labels_stay_within_the_limit() {
    assert_bounded("spanning labels", spanning_labels, LIMIT, 100);
}

#[test]
fn controls_without_a_place_in_the_text_stay_within_the_limit() {
    assert_bounded("unclaimed controls", unclaimed_controls, LIMIT, COUNT);
}

#[test]
fn definitions_stay_within_the_limit() {
    assert_bounded("character shapes", many_shapes, LIMIT, COUNT);
}

#[test]
fn a_long_style_name_is_read_once() {
    assert_bounded("long style names", long_style_names, LIMIT, COUNT);
}

#[test]
fn a_small_limit_fails_instead_of_growing() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let built = empty_paragraphs(16 * COUNT);
    let (result, spent) = run(&built, SMALL_LIMIT);
    assert_eq!(result.unwrap_err().kind(), ErrorKind::LimitExceeded);
    assert!(spent as u64 <= SMALL_LIMIT, "{spent}");
}

#[test]
fn a_document_within_the_limit_reads() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let built = plain(paragraphs(0, &[Para::new().text("hello")]));
    assert_eq!(to_markdown(&built.file()).unwrap(), "hello\n");
}

#[test]
fn a_compressed_file_of_empty_records_takes_no_more_than_its_stream_does() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let built = zero_records(4_000_000);
    let file = hwp_with(1, &built.info, std::slice::from_ref(&built.section));
    assert!(file.len() < built.section.len() / 100);
    ALLOCATOR.reset_peak_usage();
    let before = ALLOCATOR.current_usage();
    let text = to_markdown(&file).unwrap();
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    assert_eq!(text, "end\n");
    assert!(
        peak <= 3 * built.streams() + 1024 * 1024,
        "{peak} bytes for {} bytes of streams",
        built.streams()
    );
}

#[allow(
    dead_code,
    reason = "the unit tests share this fixture and this test uses part of it"
)]
#[path = "../src/fixture.rs"]
mod fixture;

#[allow(
    dead_code,
    reason = "the unit tests share this fixture and this test uses part of it"
)]
#[path = "../src/hwpx/fixture.rs"]
mod hwpx_fixture;

mod zip {
    pub(crate) fn crc32(data: &[u8]) -> u32 {
        let mut crc = u32::MAX;
        for byte in data {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
}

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
pub(crate) use hwpleaf::to_markdown;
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

trait Sample {
    fn file(&self) -> Vec<u8>;
    fn streams(&self) -> usize;
}

impl Sample for Built {
    fn file(&self) -> Vec<u8> {
        hwp_with(0, &self.info, std::slice::from_ref(&self.section))
    }

    fn streams(&self) -> usize {
        self.info.len() + self.section.len()
    }
}

struct Packed {
    header: String,
    section: String,
    items: String,
}

impl Sample for Packed {
    fn file(&self) -> Vec<u8> {
        hwpx_fixture::package_with(
            &self.header,
            std::slice::from_ref(&self.section),
            &self.items,
            &[],
            false,
        )
    }

    fn streams(&self) -> usize {
        self.header.len()
            + self.section.len()
            + hwpx_fixture::content_hpf(1, &self.items).len()
            + hwpx_fixture::CONTAINER.len()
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

fn paged_footers(count: usize) -> Built {
    let footer: Vec<Para> = (0..20)
        .map(|at| Para::new().text(&format!("footer line {at}")))
        .collect();
    let mut pages = vec![
        Para::new()
            .page_start()
            .control(16, b"foot", fixture::note(1, b"foot", &footer))
            .text("first"),
    ];
    pages.extend((0..count).map(|_| Para::new().page_start().text("page")));
    plain(paragraphs(0, &pages))
}

fn hollow_footers(count: usize) -> Built {
    let mut footer: Vec<Para> = (0..count).map(|_| Para::new().text(" ")).collect();
    footer.push(Para::new().text("x"));
    let mut pages = vec![
        Para::new()
            .page_start()
            .control(16, b"foot", fixture::note(1, b"foot", &footer))
            .text("first"),
    ];
    pages.extend((0..count / 4).map(|_| Para::new().page_start().text("page")));
    plain(paragraphs(0, &pages))
}

fn many_headers(count: usize) -> Built {
    let header = fixture::note(1, b"head", &[Para::new().text("head")]);
    let many: Vec<Para> = (0..count)
        .map(|_| Para::new().control(16, b"head", header.clone()).text("x"))
        .collect();
    plain(paragraphs(0, &many))
}

fn packed(section: String) -> Packed {
    Packed {
        header: hwpx_fixture::header(),
        section: hwpx_fixture::section(&section),
        items: String::new(),
    }
}

fn xml_elements(count: usize) -> Packed {
    let body = format!(
        "<hp:p><hp:run>{}<hp:t>end</hp:t></hp:run></hp:p>",
        "<hp:x/>".repeat(count)
    );
    packed(body)
}

fn xml_paragraphs(count: usize) -> Packed {
    packed(hwpx_fixture::text("x").repeat(count))
}

fn xml_text_runs(count: usize) -> Packed {
    let runs: String = (0..count)
        .map(|at| hwpx_fixture::run(u32::try_from(at % 2).unwrap(), &hwpx_fixture::t("x")))
        .collect();
    packed(hwpx_fixture::p(&runs))
}

fn xml_cells(count: usize) -> Packed {
    let cells: Vec<String> = (0..count)
        .map(|at| hwpx_fixture::cell(u32::try_from(at).unwrap(), 0, 1, 1, "x"))
        .collect();
    packed(hwpx_fixture::p(&hwpx_fixture::run(
        0,
        &hwpx_fixture::table(&[cells]),
    )))
}

fn xml_attributes(count: usize) -> Packed {
    let attributes: String = (0..count).map(|at| format!(" a{at}=\"value\"")).collect();
    packed(format!(
        "<hp:p{attributes}><hp:run><hp:t>x</hp:t></hp:run></hp:p>"
    ))
}

fn xml_namespaces(count: usize) -> Packed {
    let declarations: String = (0..count)
        .map(|at| format!(" xmlns:n{at}=\"urn:{at}\""))
        .collect();
    packed(format!(
        "<hp:p{declarations}><hp:run><hp:t>x</hp:t></hp:run></hp:p>"
    ))
}

fn xml_deep_chains(count: usize) -> Packed {
    let depth = 900;
    let chain = format!("{}{}", "<hp:x>".repeat(depth), "</hp:x>".repeat(depth));
    packed(hwpx_fixture::p(&hwpx_fixture::run(
        0,
        &chain.repeat(count.div_ceil(depth)),
    )))
}

fn xml_nested_tables(count: usize) -> Packed {
    let mut body = hwpx_fixture::text("deep");
    for _ in 0..30 {
        body = hwpx_fixture::p(&hwpx_fixture::run(
            0,
            &hwpx_fixture::table(&[vec![format!(
                "<hp:tc>{}</hp:tc>",
                hwpx_fixture::sub_list(&body)
            )]]),
        ));
    }
    packed(body.repeat(count.div_ceil(60)))
}

fn xml_long_text(count: usize) -> Packed {
    packed(hwpx_fixture::text(&"word ".repeat(count)))
}

fn xml_definitions(count: usize) -> Packed {
    let characters: String = (0..count)
        .map(|at| format!("<hh:charPr id=\"{at}\"><hh:fontRef hangul=\"0\"/></hh:charPr>"))
        .collect();
    let styles: String = (0..count)
        .map(|at| {
            format!("<hh:style id=\"{at}\" name=\"{at}\" engName=\"{at}\" paraPrIDRef=\"0\" charPrIDRef=\"{at}\"/>")
        })
        .collect();
    let header = hwpx_fixture::header()
        .replace(
            "<hh:charProperties>",
            &format!("<hh:charProperties>{characters}"),
        )
        .replace("<hh:styles>", &format!("<hh:styles>{styles}"));
    Packed {
        header,
        section: hwpx_fixture::section(&hwpx_fixture::text("x")),
        items: String::new(),
    }
}

fn xml_manifest_items(count: usize) -> Packed {
    Packed {
        header: hwpx_fixture::header(),
        section: hwpx_fixture::section(&hwpx_fixture::text("x")),
        items: (0..count)
            .map(|at| format!("<opf:item id=\"i{at}\" href=\"BinData/{at}.png\"/>"))
            .collect(),
    }
}

fn run(built: &impl Sample, limit: u64) -> (Result<String, hwpleaf::Error>, usize) {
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

fn assert_bounded<T: Sample>(name: &str, build: fn(usize) -> T, limit: u64, first: usize) {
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
fn a_footer_on_every_page_stays_within_the_limit() {
    assert_bounded("paged footers", paged_footers, LIMIT, COUNT / 16);
}

#[test]
fn a_footer_of_hollow_paragraphs_on_every_page_stays_within_the_limit() {
    assert_bounded("hollow footers", hollow_footers, LIMIT, COUNT / 16);
}

#[test]
fn many_headers_stay_within_the_limit() {
    assert_bounded("many headers", many_headers, LIMIT, COUNT / 16);
}

#[test]
fn xml_elements_stay_within_the_limit() {
    assert_bounded("xml elements", xml_elements, LIMIT, COUNT);
}

#[test]
fn xml_paragraphs_stay_within_the_limit() {
    assert_bounded("xml paragraphs", xml_paragraphs, LIMIT, COUNT / 4);
}

#[test]
fn xml_text_runs_stay_within_the_limit() {
    assert_bounded("xml text runs", xml_text_runs, LIMIT, COUNT / 2);
}

#[test]
fn xml_cells_stay_within_the_limit() {
    assert_bounded("xml cells", xml_cells, LIMIT, 2_500);
}

#[test]
fn xml_attributes_stay_within_the_limit() {
    assert_bounded("xml attributes", xml_attributes, LIMIT, COUNT);
}

#[test]
fn xml_namespace_declarations_stay_within_the_limit() {
    assert_bounded("xml namespaces", xml_namespaces, LIMIT, COUNT / 2);
}

#[test]
fn deep_legal_xml_nesting_stays_within_the_limit() {
    assert_bounded("xml deep chains", xml_deep_chains, LIMIT, COUNT);
}

#[test]
fn nested_tables_stay_within_the_limit() {
    assert_bounded("xml nested tables", xml_nested_tables, LIMIT, 600);
}

#[test]
fn long_xml_text_stays_within_the_limit() {
    assert_bounded("xml long text", xml_long_text, LIMIT, COUNT * 10);
}

#[test]
fn xml_definitions_stay_within_the_limit() {
    assert_bounded("xml definitions", xml_definitions, LIMIT, COUNT / 4);
}

#[test]
fn manifest_items_stay_within_the_limit() {
    assert_bounded("manifest items", xml_manifest_items, LIMIT, COUNT / 2);
}

#[test]
fn a_small_limit_fails_an_hwpx_file_instead_of_growing() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let built = xml_elements(16 * COUNT);
    let (result, spent) = run(&built, SMALL_LIMIT);
    assert_eq!(result.unwrap_err().kind(), ErrorKind::LimitExceeded);
    assert!(spent as u64 <= SMALL_LIMIT, "{spent}");
}

#[test]
fn an_hwpx_document_within_the_limit_reads() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let built = packed(hwpx_fixture::text("hello"));
    assert_eq!(to_markdown(&built.file()).unwrap(), "hello\n");
}

#[test]
fn a_compressed_hwpx_section_of_blanks_takes_no_more_than_its_stream_does() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let blanks = " ".repeat(8_000_000);
    let section = hwpx_fixture::section(&format!("{blanks}{}", hwpx_fixture::text("end")));
    let file = hwpx_fixture::package(
        &hwpx_fixture::header(),
        std::slice::from_ref(&section),
        "",
        &[],
    );
    assert!(file.len() < section.len() / 100);
    ALLOCATOR.reset_peak_usage();
    let before = ALLOCATOR.current_usage();
    let text = to_markdown(&file).unwrap();
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    assert_eq!(text, "end\n");
    assert!(
        peak <= 3 * section.len() + 1024 * 1024,
        "{peak} bytes for {} bytes of section",
        section.len()
    );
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

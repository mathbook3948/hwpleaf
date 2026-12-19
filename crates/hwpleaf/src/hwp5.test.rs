use super::*;
use crate::fixture::Para;
use crate::fixture::Shapes;
use crate::fixture::SheetCell::Empty;
use crate::fixture::SheetCell::Number;
use crate::fixture::SheetCell::Text;
use crate::fixture::compound_streams;
use crate::fixture::compress;
use crate::fixture::doc_info;
use crate::fixture::file_header;
use crate::fixture::hwp_with;
use crate::fixture::hwp_with_streams;
use crate::fixture::ole;
use crate::fixture::paragraphs;
use crate::fixture::storage_data;
use crate::fixture::text_art;
use crate::fixture::vt_chart;

fn body(text: &str) -> Vec<u8> {
    paragraphs(0, &[Para::new().text(text)])
}

fn info() -> Vec<u8> {
    doc_info(&Shapes::plain())
}

fn first_text(document: &Document) -> String {
    match &document.sections[0].paragraphs[0].content[0] {
        crate::source::Inline::Text { text, .. } => text.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_uncompressed_and_a_compressed_document_read_the_same() {
    let plain = hwp_with(0, &info(), &[body("hello")]);
    let packed = hwp_with(1, &info(), &[body("hello")]);
    let limits = Limits::default();
    let one = read(&plain, &limits, &mut Budget::unlimited()).unwrap();
    let two = read(&packed, &limits, &mut Budget::unlimited()).unwrap();
    assert_eq!(one, two);
    assert_eq!(first_text(&one), "hello");
}

#[test]
fn sections_are_read_in_order_until_one_is_missing() {
    let file = hwp_with(0, &info(), &[body("a"), body("b"), body("c")]);
    let document = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap();
    assert_eq!(document.sections.len(), 3);
}

#[test]
fn a_compound_file_without_a_file_header_is_not_hwp() {
    let file = compound_streams(&[("WordDocument", b"data")]);
    let error = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotHwp);
}

#[test]
fn a_file_header_with_another_signature_is_not_hwp() {
    let mut header = file_header(0);
    header[0] = b'X';
    let file = compound_streams(&[("FileHeader", &header)]);
    let error = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotHwp);
}

#[test]
fn a_password_and_drm_are_unsupported_even_with_the_distribution_flag() {
    for attributes in [
        1 << 1,
        1 << 4,
        (1 << 2) | (1 << 1),
        (1 << 2) | (1 << 4),
        (1 << 1) | 1,
    ] {
        let file = hwp_with(attributes, &info(), &[body("x")]);
        let error = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported, "{attributes}");
    }
}

#[test]
fn a_document_without_doc_info_or_body_is_damaged() {
    let header = file_header(0);
    let no_info = compound_streams(&[("FileHeader", &header)]);
    assert_eq!(
        read(&no_info, &Limits::default(), &mut Budget::unlimited())
            .unwrap_err()
            .kind(),
        ErrorKind::Damaged
    );
    let info = info();
    let no_body = compound_streams(&[("FileHeader", &header), ("DocInfo", &info)]);
    assert_eq!(
        read(&no_body, &Limits::default(), &mut Budget::unlimited())
            .unwrap_err()
            .kind(),
        ErrorKind::Damaged
    );
}

#[test]
fn a_cut_compound_file_is_damaged() {
    let file = hwp_with(0, &info(), &[body("hello")]);
    let error = read(&file[..300], &Limits::default(), &mut Budget::unlimited()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn a_section_cut_in_the_middle_gives_the_paragraphs_before_the_cut() {
    let mut text = paragraphs(0, &[Para::new().text("kept"), Para::new().text("lost")]);
    text.truncate(text.len() - 10);
    let file = hwp_with(0, &info(), &[text]);
    let document = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap();
    assert_eq!(first_text(&document), "kept");
}

#[test]
fn a_compressed_section_with_a_damaged_tail_gives_what_inflated() {
    let lines: Vec<Para> = (0..400)
        .map(|n| Para::new().text(&format!("line {n}")))
        .collect();
    let mut packed = crate::fixture::compress(&paragraphs(0, &lines));
    let cut = packed.len() / 2;
    packed.truncate(cut);
    let header = file_header(1);
    let info = crate::fixture::compress(&info());
    let file = compound_streams(&[
        ("FileHeader", &header),
        ("DocInfo", &info),
        ("BodyText/Section0", &packed),
    ]);
    let document = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap();
    assert!(!document.sections[0].paragraphs.is_empty());
    assert_eq!(first_text(&document), "line 0");
}

#[test]
fn a_stream_larger_than_the_limit_fails_with_the_limit_error() {
    let file = hwp_with(0, &info(), &[body(&"x".repeat(5000))]);
    let limits = Limits {
        max_stream_bytes: 1000,
        ..Limits::default()
    };
    assert_eq!(
        read(&file, &limits, &mut Budget::new(&limits))
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn a_stream_that_inflates_past_the_limit_fails_before_it_grows() {
    let file = hwp_with(1, &info(), &[body(&"x".repeat(200_000))]);
    let limits = Limits {
        max_stream_bytes: 10_000,
        ..Limits::default()
    };
    assert_eq!(
        read(&file, &limits, &mut Budget::new(&limits))
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn streams_together_past_the_total_limit_fail() {
    let file = hwp_with(
        0,
        &info(),
        &[body(&"x".repeat(3000)), body(&"y".repeat(3000))],
    );
    let limits = Limits {
        max_total_bytes: 4000,
        ..Limits::default()
    };
    assert_eq!(
        read(&file, &limits, &mut Budget::new(&limits))
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn more_records_than_the_limit_fail() {
    let many: Vec<Para> = (0..50).map(|_| Para::new().text("x")).collect();
    let file = hwp_with(0, &info(), &[paragraphs(0, &many)]);
    let limits = Limits {
        max_records: 20,
        ..Limits::default()
    };
    assert_eq!(
        read(&file, &limits, &mut Budget::new(&limits))
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn a_distribution_document_reads_like_any_other() {
    let limits = Limits::default();
    let plain = read(
        &hwp_with(0, &info(), &[body("hello")]),
        &limits,
        &mut Budget::unlimited(),
    );
    for attributes in [1 << 2, (1 << 2) | 1] {
        let file = hwp_with(attributes, &info(), &[body("hello"), body("again")]);
        let document = read(&file, &limits, &mut Budget::unlimited()).unwrap();
        assert_eq!(document.sections.len(), 2, "{attributes}");
        assert_eq!(first_text(&document), "hello", "{attributes}");
        assert_eq!(document.sections[0], plain.as_ref().unwrap().sections[0]);
    }
}

#[test]
fn a_distribution_document_without_view_text_is_damaged() {
    let header = file_header(1 << 2);
    let info = info();
    let body = body("x");
    let file = compound_streams(&[
        ("FileHeader", &header),
        ("DocInfo", &info),
        ("BodyText/Section0", &body),
    ]);
    let error = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn a_view_text_stream_without_its_record_is_damaged() {
    let header = file_header(1 << 2);
    let info = info();
    let body = body("x");
    let file = compound_streams(&[
        ("FileHeader", &header),
        ("DocInfo", &info),
        ("ViewText/Section0", &body),
    ]);
    let error = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn a_view_text_stream_cut_inside_its_blocks_gives_the_paragraphs_before_the_cut() {
    let lines: Vec<Para> = (0..40)
        .map(|n| Para::new().text(&format!("line {n}")))
        .collect();
    let section = paragraphs(0, &lines);
    let mut stream = crate::fixture::view_stream(7, &crate::fixture::DISTRIBUTION_KEY, &section);
    stream.truncate(stream.len() / 2 + 3);
    let header = file_header(1 << 2);
    let info = info();
    let file = compound_streams(&[
        ("FileHeader", &header),
        ("DocInfo", &info),
        ("ViewText/Section0", &stream),
    ]);
    let document = read(&file, &Limits::default(), &mut Budget::unlimited()).unwrap();
    let count = document.sections[0].paragraphs.len();
    assert!(count > 0 && count < 40, "{count}");
}

#[test]
fn a_decrypted_stream_counts_against_the_limits() {
    let file = hwp_with(1 << 2, &info(), &[body(&"x".repeat(400))]);
    let small = Limits {
        max_stream_bytes: 300,
        ..Limits::default()
    };
    let error = read(&file, &small, &mut Budget::unlimited()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn an_ole_object_that_keeps_a_chart_is_its_table_whether_its_storage_is_compressed_or_not() {
    let xml = "<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart><c:plotArea><c:barChart><c:ser><c:tx><c:v>A</c:v></c:tx><c:cat><c:strLit><c:pt idx=\"0\"><c:v>x</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:pt idx=\"0\"><c:v>1</c:v></c:pt></c:numLit></c:val></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>";
    let storage = compound_streams(&[("OOXMLChartContents", xml.as_bytes())]);
    let mut prefixed = u32::try_from(storage.len()).unwrap().to_le_bytes().to_vec();
    prefixed.extend(&storage);
    let mut shapes = Shapes::plain();
    shapes.bin_data = vec![storage_data(1)];
    let section = paragraphs(
        0,
        &[Para::new().text("Figure").control(11, b"gso ", ole(1, 1))],
    );
    let expected = "Figure\n\n|  | A |\n| --- | --- |\n| x | 1 |\n";
    let plain = hwp_with_streams(
        0,
        &doc_info(&shapes),
        std::slice::from_ref(&section),
        &[("BinData/BIN0001.OLE", &prefixed)],
    );
    assert_eq!(crate::to_markdown(&plain).unwrap(), expected);
    let packed_storage = compress(&prefixed);
    for storage in [&prefixed, &packed_storage] {
        let packed = hwp_with_streams(
            1,
            &doc_info(&shapes),
            std::slice::from_ref(&section),
            &[("BinData/BIN0001.OLE", storage)],
        );
        assert_eq!(crate::to_markdown(&packed).unwrap(), expected);
    }
}

#[test]
fn an_older_chart_is_the_table_of_its_data_sheet() {
    let sheet = vt_chart(&[
        &[Empty, Text("Fund"), Text("Spend")],
        &[Text("2010"), Number(328.0), Number(11.0)],
        &[Text("2020"), Number(812.0), Empty],
    ]);
    let storage = compound_streams(&[("Contents", &sheet)]);
    let mut prefixed = u32::try_from(storage.len()).unwrap().to_le_bytes().to_vec();
    prefixed.extend(&storage);
    let mut shapes = Shapes::plain();
    shapes.bin_data = vec![storage_data(1)];
    let section = paragraphs(
        0,
        &[Para::new().text("Figure").control(11, b"gso ", ole(1, 1))],
    );
    let file = hwp_with_streams(
        0,
        &doc_info(&shapes),
        &[section],
        &[("BinData/BIN0001.OLE", &prefixed)],
    );
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "Figure\n\n|  | Fund | Spend |\n| --- | --- | --- |\n| 2010 | 328 | 11 |\n| 2020 | 812 |\n"
    );
}

#[test]
fn an_ole_object_without_a_chart_or_without_its_storage_adds_nothing() {
    let mut shapes = Shapes::plain();
    shapes.bin_data = vec![storage_data(1), storage_data(2)];
    let section = paragraphs(
        0,
        &[Para::new()
            .text("a")
            .control(11, b"gso ", ole(1, 1))
            .control(11, b"gso ", ole(1, 2))],
    );
    let other = compound_streams(&[("Contents", b"own chart data")]);
    let file = hwp_with_streams(
        0,
        &doc_info(&shapes),
        &[section],
        &[("BinData/BIN0001.OLE", &other)],
    );
    assert_eq!(crate::to_markdown(&file).unwrap(), "a\n");
}

#[test]
fn text_art_is_the_text_it_draws_one_line_per_line() {
    let section = paragraphs(
        0,
        &[Para::new()
            .text("Logo")
            .control(11, b"gso ", text_art(1, "Big\r\nnews"))],
    );
    let file = hwp_with(0, &info(), &[section]);
    assert_eq!(crate::to_markdown(&file).unwrap(), "Logo\n\nBig\\\nnews\n");
    let ending = paragraphs(
        0,
        &[Para::new().control(11, b"gso ", text_art(1, "Big\r\n"))],
    );
    let file = hwp_with(0, &info(), &[ending]);
    assert_eq!(crate::to_markdown(&file).unwrap(), "Big\n");
}

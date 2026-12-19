use crate::ErrorKind;
use crate::Limits;
use crate::Options;
use crate::hwpx::fixture::cell;
use crate::hwpx::fixture::header;
use crate::hwpx::fixture::hwpx;
use crate::hwpx::fixture::p;
use crate::hwpx::fixture::package;
use crate::hwpx::fixture::run;
use crate::hwpx::fixture::section;
use crate::hwpx::fixture::t;
use crate::hwpx::fixture::table;
use crate::hwpx::fixture::text;
use crate::hwpx::fixture::zip;
use crate::work::measure_file;

fn assert_linear(build: impl Fn(usize) -> String) {
    crate::work::assert_files_linear(|n| hwpx(&[section(&build(n))]));
}

#[test]
fn many_paragraphs_cost_work_in_proportion() {
    assert_linear(|n| (0..n * 10).map(|k| text(&format!("p{k}"))).collect());
}

#[test]
fn many_runs_in_one_paragraph_cost_work_in_proportion() {
    assert_linear(|n| {
        p(&(0..n * 10)
            .map(|k| run(k as u32 % 7, &t("x")))
            .collect::<String>())
    });
}

#[test]
fn many_text_pieces_in_one_text_element_cost_work_in_proportion() {
    assert_linear(|n| text(&"a<hp:tab/>b<hp:lineBreak/>".repeat(n * 10)));
}

#[test]
fn many_deletions_open_at_once_cost_work_in_proportion() {
    assert_linear(|n| {
        let begins: String = (0..n * 10)
            .map(|k| format!("<hp:deleteBegin Id=\"{k}\"/>x"))
            .collect();
        let ends: String = (0..n * 10)
            .map(|k| format!("<hp:deleteEnd Id=\"{k}\"/>y"))
            .collect();
        text(&(begins + &ends))
    });
}

#[test]
fn many_attributes_on_one_element_cost_work_in_proportion() {
    assert_linear(|n| {
        let attributes: String = (0..n * 10).map(|k| format!(" a{k}=\"v\"")).collect();
        format!("<hp:p{attributes}><hp:run><hp:t>x</hp:t></hp:run></hp:p>")
    });
}

#[test]
fn many_namespace_declarations_cost_work_in_proportion() {
    assert_linear(|n| {
        let declarations: String = (0..n * 10)
            .map(|k| format!(" xmlns:n{k}=\"urn:{k}\""))
            .collect();
        format!("<hp:p{declarations}><hp:run><hp:t>x</hp:t></hp:run></hp:p>")
    });
}

#[test]
fn a_table_whose_cells_claim_huge_spans_costs_only_its_cells() {
    assert_linear(|n| {
        let cells: Vec<String> = (0..n * 4)
            .map(|k| {
                format!(
                    "<hp:tc>{}<hp:cellAddr colAddr=\"{k}\" rowAddr=\"{}\"/><hp:cellSpan colSpan=\"4294967295\" rowSpan=\"4294967295\"/></hp:tc>",
                    crate::hwpx::fixture::sub_list(&text("x")),
                    k * 1000
                )
            })
            .collect();
        p(&run(0, &table(&[cells])))
    });
}

#[test]
fn many_cells_cost_work_in_proportion() {
    assert_linear(|n| {
        let rows: Vec<Vec<String>> = (0..n * 4)
            .map(|k| vec![cell(0, u32::try_from(k).unwrap(), 1, 1, "c")])
            .collect();
        p(&run(0, &table(&rows)))
    });
}

#[test]
fn many_footnotes_cost_work_in_proportion() {
    assert_linear(|n| {
        let note = format!(
            "<hp:ctrl><hp:footNote>{}</hp:footNote></hp:ctrl>",
            crate::hwpx::fixture::sub_list(&text("note"))
        );
        p(&run(0, &note.repeat(n * 5)))
    });
}

#[test]
fn many_switches_cost_work_in_proportion() {
    assert_linear(|n| {
        let switch = "<hp:switch><hp:case hp:required-namespace=\"urn:x\"><hp:t>a</hp:t></hp:case><hp:default><hp:t>b</hp:t></hp:default></hp:switch>";
        p(&run(0, &switch.repeat(n * 10)))
    });
}

#[test]
fn xml_nested_past_the_depth_limit_fails_instead_of_recursing() {
    let depth = 200_000;
    let body = format!(
        "{}{}",
        "<hp:p><hp:run>".repeat(depth),
        "</hp:run></hp:p>".repeat(depth)
    );
    let bytes = hwpx(&[section(&body)]);
    assert_eq!(
        crate::to_markdown(&bytes).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn paragraphs_nested_in_tables_past_the_depth_limit_read_without_recursing_deeper() {
    let mut body = text("core");
    for _ in 0..120 {
        body = p(&run(
            0,
            &table(&[vec![format!(
                "<hp:tc>{}</hp:tc>",
                crate::hwpx::fixture::sub_list(&body)
            )]]),
        ));
    }
    let bytes = hwpx(&[section(&body)]);
    let result = crate::to_markdown(&bytes);
    assert!(result.is_ok() || result.unwrap_err().kind() == ErrorKind::LimitExceeded);
}

#[test]
fn a_zip_bomb_stops_at_the_stream_limit() {
    let big = vec![b' '; 64 * 1024 * 1024];
    let head = header();
    let mut body = b"<hs:sec xmlns:hs=\"x\">".to_vec();
    body.extend_from_slice(&big);
    let bytes = zip(
        &[
            ("Contents/header.xml", head.as_bytes()),
            ("Contents/section0.xml", &body),
        ],
        true,
    );
    let limits = Limits {
        max_stream_bytes: 1024 * 1024,
        ..Limits::default()
    };
    let error = crate::to_markdown_with(&bytes, &Options::default().limits(limits)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn many_small_parts_stop_at_the_total_limit() {
    let head = header();
    let body = section(&text("x"));
    let mut entries: Vec<(String, Vec<u8>)> =
        vec![("Contents/header.xml".into(), head.into_bytes())];
    for index in 0..40 {
        entries.push((
            format!("Contents/section{index}.xml"),
            body.clone().into_bytes(),
        ));
    }
    let borrowed: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(n, d)| (n.as_str(), d.as_slice()))
        .collect();
    let bytes = zip(&borrowed, true);
    let limits = Limits {
        max_total_bytes: 4096,
        ..Limits::default()
    };
    let error = crate::to_markdown_with(&bytes, &Options::default().limits(limits)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn more_xml_nodes_than_the_record_budget_fail() {
    let bytes = hwpx(&[section(
        &(0..200).map(|k| text(&format!("{k}"))).collect::<String>(),
    )]);
    let limits = Limits {
        max_records: 100,
        ..Limits::default()
    };
    let error = crate::to_markdown_with(&bytes, &Options::default().limits(limits)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn a_package_that_lists_the_same_part_many_times_costs_work_in_proportion() {
    let build = |n: usize| {
        let items: String = (0..n)
            .map(|k| format!("<opf:item id=\"i{k}\" href=\"BinData/{k}.png\"/>"))
            .collect();
        package(&header(), &[section(&text("x"))], &items, &[])
    };
    let (small, _) = measure_file(&build(500));
    let (large, _) = measure_file(&build(2000));
    assert!(large <= 5 * small + 4096, "work {small} then {large}");
}

#[test]
fn every_prefix_of_a_package_is_handled() {
    let bytes = hwpx(&[section(&(text("a") + &text("b")))]);
    for length in (0..bytes.len()).step_by(7) {
        let _ = crate::to_markdown(bytes.get(..length).unwrap());
    }
}

#[test]
fn a_damaged_chart_part_is_skipped_and_the_switch_falls_back_to_its_default() {
    let part = "<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart><c:title><c:tx><c:v>MARK</c:v></c:tx></c:title></c:chart></c:chartSpace>";
    let switch = "<hp:switch><hp:case hp:required-namespace=\"http://www.hancom.co.kr/hwpml/2016/ooxmlchart\"><hp:chart chartIDRef=\"Chart/chart1.xml\"/></hp:case><hp:default><hp:t>fallback</hp:t></hp:default></hp:switch>";
    let mut bytes = crate::hwpx::fixture::package_with(
        &header(),
        &[section(&p(&run(0, switch)))],
        "",
        &[("Chart/chart1.xml", part.as_bytes())],
        false,
    );
    let at = bytes
        .windows(4)
        .position(|window| window == b"MARK")
        .unwrap();
    bytes[at] = b'N';
    assert_eq!(crate::to_markdown(&bytes).unwrap(), "fallback\n");
}

#[test]
fn a_damaged_ole_storage_is_skipped() {
    use crate::fixture::SheetCell::Empty;
    use crate::fixture::SheetCell::Number;
    use crate::fixture::SheetCell::Text;
    let sheet = crate::fixture::vt_chart(&[&[Empty, Text("MARK")], &[Text("x"), Number(2.0)]]);
    let storage = crate::fixture::compound_streams(&[("Contents", &sheet)]);
    let items = "<opf:item id=\"ole1\" href=\"BinData/ole1.ole\" isEmbeded=\"1\"/>";
    let body = p(&run(0, "<hp:t>a</hp:t><hp:ole binaryItemIDRef=\"ole1\"/>"));
    let mut bytes = crate::hwpx::fixture::package_with(
        &header(),
        &[section(&body)],
        items,
        &[("BinData/ole1.ole", &storage)],
        false,
    );
    let mark: Vec<u8> = "MARK".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let at = bytes
        .windows(mark.len())
        .position(|window| window == mark)
        .unwrap();
    bytes[at] = b'N';
    assert_eq!(crate::to_markdown(&bytes).unwrap(), "a\n");
}

#[test]
fn an_ole_object_over_the_part_limit_is_skipped_and_the_text_stays() {
    let big = vec![7u8; 64 * 1024];
    let items = "<opf:item id=\"ole1\" href=\"BinData/ole1.ole\" isEmbeded=\"1\"/><opf:item id=\"ole2\" href=\"BinData/ole2.ole\" isEmbeded=\"1\"/>";
    let body = p(&run(0, "<hp:t>a</hp:t><hp:ole binaryItemIDRef=\"ole1\"/>"));
    let bytes = crate::hwpx::fixture::package_with(
        &header(),
        &[section(&body)],
        items,
        &[("BinData/ole1.ole", &big), ("BinData/ole2.ole", &big)],
        false,
    );
    let limits = Limits {
        max_stream_bytes: 16 * 1024,
        ..Limits::default()
    };
    let text = crate::to_markdown_with(&bytes, &Options::default().limits(limits)).unwrap();
    assert_eq!(text, "a\n");
}

#[test]
fn many_memos_cost_work_in_proportion() {
    assert_linear(|n| {
        let memo = format!(
            "<hp:ctrl><hp:fieldBegin id=\"5\" type=\"MEMO\"><hp:parameters><hp:stringParam name=\"Author\">a</hp:stringParam></hp:parameters><hp:subList>{}</hp:subList></hp:fieldBegin></hp:ctrl><hp:t>x</hp:t><hp:ctrl><hp:fieldEnd beginIDRef=\"5\"/></hp:ctrl>",
            text("note")
        );
        p(&run(0, &memo.repeat(n * 10)))
    });
}

use super::*;
use crate::fixture::SheetCell::Empty;
use crate::fixture::SheetCell::Number;
use crate::fixture::SheetCell::Text;
use crate::fixture::vt_chart;

fn read_sheet(contents: &[u8]) -> Option<Chart> {
    read(contents, &mut Budget::unlimited())
}

fn points(points: &[(u64, &str)]) -> Vec<(u64, String)> {
    points
        .iter()
        .map(|(index, text)| (*index, (*text).to_string()))
        .collect()
}

#[test]
fn the_first_row_names_the_series_and_the_first_column_names_the_categories() {
    let sheet = vt_chart(&[
        &[Empty, Text("적립금"), Text("수입")],
        &[Text("2010년"), Number(328.0), Number(0.1 + 0.2)],
        &[Text("2020년"), Number(812.5), Number(70.0)],
    ]);
    let chart = read_sheet(&sheet).unwrap();
    assert_eq!(chart.title, "");
    assert_eq!(chart.series.len(), 2);
    assert_eq!(chart.series[0].name, "적립금");
    assert_eq!(
        chart.series[0].categories,
        points(&[(0, "2010년"), (1, "2020년")])
    );
    assert_eq!(chart.series[0].values, points(&[(0, "328"), (1, "812.5")]));
    assert_eq!(chart.series[1].name, "수입");
    assert!(chart.series[1].categories.is_empty());
    assert_eq!(chart.series[1].values, points(&[(0, "0.3"), (1, "70")]));
}

#[test]
fn an_empty_cell_leaves_its_point_out() {
    let sheet = vt_chart(&[
        &[Empty, Text("A")],
        &[Text(" "), Number(1.0)],
        &[Empty, Number(2.0)],
        &[Text("x"), Empty],
    ]);
    let chart = read_sheet(&sheet).unwrap();
    assert_eq!(chart.series[0].categories, points(&[(0, " "), (2, "x")]));
    assert_eq!(chart.series[0].values, points(&[(0, "1"), (1, "2")]));
}

#[test]
fn a_sheet_without_values_or_with_an_unknown_cell_is_not_read() {
    let labels = vt_chart(&[&[Empty, Text("A")], &[Text("x"), Empty]]);
    assert_eq!(read_sheet(&labels), None);
    let single = vt_chart(&[&[Empty], &[Number(1.0)]]);
    assert_eq!(read_sheet(&single), None);
    let mut unknown = vt_chart(&[&[Empty, Text("A")], &[Text("x"), Number(1.0)]]);
    let at = unknown
        .windows(8)
        .position(|window| window == b"VtDouble")
        .unwrap();
    unknown[at + 2] = b'X';
    assert_eq!(read_sheet(&unknown), None);
}

#[test]
fn text_without_its_wide_copy_or_a_cut_stream_is_not_read() {
    let sheet = vt_chart(&[&[Empty, Text("A")], &[Text("x"), Number(1.0)]]);
    for end in 0..sheet.len() {
        assert_eq!(read_sheet(&sheet[..end]), None, "{end}");
    }
    let mut narrow = sheet.clone();
    let at = narrow
        .windows(4)
        .position(|window| window == [b'?', 0, 0, b'A'])
        .unwrap();
    narrow[at + 1] = b'?';
    narrow[at + 2] = b'?';
    assert_eq!(read_sheet(&narrow), None);
}

#[test]
fn the_sheet_counts_against_the_budget() {
    let sheet = vt_chart(&[&[Empty, Text("A")], &[Text("x"), Number(1.0)]]);
    let mut budget = Budget::unlimited();
    read(&sheet, &mut budget).unwrap();
    let mut small = crate::budget::Budget::new(&crate::Limits {
        max_memory_bytes: 64,
        ..crate::Limits::default()
    });
    assert_eq!(read(&sheet, &mut small), None);
}

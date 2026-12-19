use super::*;

fn record(kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend(u16::try_from(data.len()).unwrap().to_le_bytes());
    out.extend(data);
    out
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn unicode(text: &str) -> Vec<u8> {
    let mut out = u16::try_from(text.encode_utf16().count())
        .unwrap()
        .to_le_bytes()
        .to_vec();
    out.push(1);
    out.extend(wide(text));
    out
}

fn short_unicode(text: &str) -> Vec<u8> {
    let mut out = vec![u8::try_from(text.encode_utf16().count()).unwrap(), 1];
    out.extend(wide(text));
    out
}

fn cell(kind: u16, row: u16, column: u16, format: u16, rest: &[u8]) -> Vec<u8> {
    let mut data = row.to_le_bytes().to_vec();
    data.extend(column.to_le_bytes());
    data.extend(format.to_le_bytes());
    data.extend(rest);
    record(kind, &data)
}

fn link(id: u8, formula: &[u8]) -> Vec<u8> {
    let kind = if formula.is_empty() { 1 } else { REFERENCE };
    let mut data = vec![id, kind, 0, 0, 0, 0];
    data.extend(u16::try_from(formula.len()).unwrap().to_le_bytes());
    data.extend(formula);
    record(LINK, &data)
}

fn area(extern_index: u16, rows: (u16, u16), columns: (u16, u16)) -> Vec<u8> {
    let mut out = vec![AREA_3D[0]];
    for value in [extern_index, rows.0, rows.1, columns.0, columns.1] {
        out.extend(value.to_le_bytes());
    }
    out
}

fn reference(extern_index: u16, row: u16, column: u16) -> Vec<u8> {
    let mut out = vec![REF_3D[1]];
    for value in [extern_index, row, column | 0xC000] {
        out.extend(value.to_le_bytes());
    }
    out
}

fn label(link: u16, text: &str) -> Vec<u8> {
    let mut out = record(TEXT, &[0; 32]);
    out.extend(record(BEGIN, &[]));
    out.extend(record(
        OBJECT_LINK,
        &[link.to_le_bytes(), [0; 2], [0; 2]].concat(),
    ));
    let mut series_text = vec![0, 0];
    series_text.extend(short_unicode(text));
    out.extend(record(SERIES_TEXT, &series_text));
    out.extend(record(END, &[]));
    out
}

fn chart_sheet(series: &[Vec<u8>]) -> Vec<u8> {
    let mut out = record(BOF, &[0, 6, 0x20, 0, 0, 0, 0, 0]);
    out.extend(record(BEGIN, &[]));
    out.extend(label(TITLE, "Pension  outlook"));
    for one in series {
        out.extend(record(SERIES, &[0; 12]));
        out.extend(record(BEGIN, &[]));
        out.extend(one);
        out.extend(label(4, "57"));
        out.extend(record(END, &[]));
    }
    out.extend(label(CATEGORY_AXIS, "Year"));
    out.extend(label(VALUE_AXIS, "Share"));
    out.extend(record(END, &[]));
    out.extend(record(EOF, &[]));
    out
}

fn one_series(name: &[u8], cached: &str, values: &[u8], categories: &[u8]) -> Vec<u8> {
    let mut out = link(NAME, name);
    let mut series_text = vec![0, 0];
    series_text.extend(short_unicode(cached));
    out.extend(record(SERIES_TEXT, &series_text));
    out.extend(link(VALUES, values));
    out.extend(link(CATEGORIES, categories));
    out.extend(link(3, &[]));
    out
}

fn worksheet() -> Vec<u8> {
    let rk = |value: u32, hundredths: bool| (value << 2) | 2 | u32::from(hundredths);
    let mut multiple = 2u16.to_le_bytes().to_vec();
    multiple.extend(1u16.to_le_bytes());
    for (format, value) in [(0u16, rk(2020, false)), (0, rk(700, true))] {
        multiple.extend(format.to_le_bytes());
        multiple.extend(value.to_le_bytes());
    }
    multiple.extend(2u16.to_le_bytes());
    let mut text_result = [0u8; 14];
    text_result[6..8].copy_from_slice(&FORMULA_NOT_NUMBER);
    let mut number_result = 0.25f64.to_le_bytes().to_vec();
    number_result.extend([0; 6]);
    let mut out = record(BOF, &[0, 6, 0x10, 0, 0, 0, 0, 0]);
    out.extend(cell(LABEL_SST, 0, 2, 0, &0u32.to_le_bytes()));
    out.extend(cell(LABEL_SST, 0, 3, 0, &1u32.to_le_bytes()));
    out.extend(cell(RK, 1, 1, 0, &rk(2010, false).to_le_bytes()));
    out.extend(cell(RK, 1, 2, 0, &rk(2525, true).to_le_bytes()));
    out.extend(cell(NUMBER, 1, 3, 1, &0.125f64.to_le_bytes()));
    out.extend(record(MUL_RK, &multiple));
    out.extend(cell(FORMULA, 2, 3, 1, &number_result));
    out.extend(cell(LABEL, 3, 1, 0, &unicode("2030")));
    out.extend(cell(FORMULA, 3, 2, 0, &text_result));
    out.extend(record(STRING, &unicode("n/a")));
    out.extend(record(EOF, &[]));
    out
}

fn shared_strings_records() -> Vec<u8> {
    let mut first = 4u32.to_le_bytes().to_vec();
    first.extend(3u32.to_le_bytes());
    first.extend(unicode("Fund"));
    first.extend(5u16.to_le_bytes());
    first.push(1);
    first.extend(wide("Sp"));
    let mut more = vec![0];
    more.extend(b"end");
    more.extend(unicode("Gap"));
    let mut out = record(SHARED_STRINGS, &first);
    out.extend(record(CONTINUE, &more));
    out
}

struct Book {
    active: u16,
    book: [u8; 2],
}

fn workbook(book: &Book, series: &[Vec<u8>]) -> Vec<u8> {
    let chart = chart_sheet(series);
    let sheet = worksheet();
    let globals = |offsets: [u32; 2]| {
        let mut out = record(BOF, &[0, 6, 5, 0, 0, 0, 0, 0]);
        let mut window = [0u8; 18];
        window[ACTIVE_SHEET_AT..ACTIVE_SHEET_AT + 2].copy_from_slice(&book.active.to_le_bytes());
        out.extend(record(WINDOW, &window));
        out.extend(record(
            NUMBER_FORMAT,
            &[164u16.to_le_bytes().to_vec(), unicode("0.0%")].concat(),
        ));
        for format in [0u16, 164] {
            let mut data = [0u8; 20];
            data[2..4].copy_from_slice(&format.to_le_bytes());
            out.extend(record(CELL_FORMAT, &data));
        }
        for (offset, kind) in offsets.into_iter().zip([CHART_SHEET, 0]) {
            let mut data = offset.to_le_bytes().to_vec();
            data.extend([0, kind]);
            data.extend(short_unicode("Sheet"));
            out.extend(record(BOUND_SHEET, &data));
        }
        out.extend(record(SUP_BOOK, &[[2, 0], book.book].concat()));
        let mut externs = 1u16.to_le_bytes().to_vec();
        for value in [0u16, 1, 1] {
            externs.extend(value.to_le_bytes());
        }
        out.extend(record(EXTERN_SHEET, &externs));
        out.extend(shared_strings_records());
        out.extend(record(EOF, &[]));
        out
    };
    let length = u32::try_from(globals([0, 0]).len()).unwrap();
    let chart_length = u32::try_from(chart.len()).unwrap();
    let mut out = globals([length, length + chart_length]);
    out.extend(chart);
    out.extend(sheet);
    out
}

fn sample_series() -> Vec<Vec<u8>> {
    vec![
        one_series(
            &reference(0, 0, 2),
            "ignored",
            &area(0, (1, 3), (2, 2)),
            &area(0, (1, 3), (1, 1)),
        ),
        one_series(
            &reference(0, 5, 3),
            "Spend  cached",
            &[
                area(0, (1, 1), (3, 3)),
                vec![UNION],
                area(0, (2, 3), (3, 3)),
            ]
            .concat(),
            &[],
        ),
    ]
}

const SELF: Book = Book {
    active: 0,
    book: SELF_REFERENCE,
};

fn points(points: &[(u64, &str)]) -> Vec<(u64, String)> {
    points
        .iter()
        .map(|(index, text)| (*index, (*text).to_string()))
        .collect()
}

#[test]
fn the_active_chart_sheet_takes_its_series_from_the_cells_it_refers_to() {
    let bytes = workbook(&SELF, &sample_series());
    let chart = read(&bytes, &mut Budget::unlimited()).unwrap();
    assert_eq!(chart.title, "Pension outlook");
    assert_eq!(chart.across, "Year");
    assert_eq!(chart.axes, vec![(ChartAxis::Value, "Share".to_string())]);
    assert_eq!(chart.series.len(), 2);
    assert_eq!(chart.series[0].name, "Fund");
    assert_eq!(
        chart.series[0].categories,
        points(&[(0, "2010"), (1, "2020"), (2, "2030")])
    );
    assert_eq!(
        chart.series[0].values,
        points(&[(0, "25.25"), (1, "7"), (2, "n/a")])
    );
    assert_eq!(chart.series[1].name, "Spend cached");
    assert!(chart.series[1].categories.is_empty());
    assert_eq!(
        chart.series[1].values,
        points(&[(0, "12.5%"), (1, "25.0%")])
    );
}

#[test]
fn shared_strings_continue_across_records_with_their_own_width() {
    let bytes = shared_strings_records();
    let mut records = Records::new(&bytes, 0);
    let (_, first) = records.next().unwrap();
    let (_, more) = records.next().unwrap();
    let strings = shared_strings(vec![first, more], &mut Budget::unlimited()).unwrap();
    assert_eq!(strings, vec!["Fund", "Spend", "Gap"]);
}

#[test]
fn a_worksheet_on_top_or_a_reference_to_another_workbook_is_not_read() {
    let worksheet_on_top = workbook(
        &Book {
            active: 1,
            book: SELF_REFERENCE,
        },
        &sample_series(),
    );
    assert_eq!(read(&worksheet_on_top, &mut Budget::unlimited()), None);
    let other_book = workbook(
        &Book {
            active: 0,
            book: [3, 0],
        },
        &sample_series(),
    );
    assert_eq!(read(&other_book, &mut Budget::unlimited()), None);
}

#[test]
fn an_area_too_large_or_a_cut_stream_is_not_read() {
    let huge = vec![one_series(&[], "A", &area(0, (0, 0xFFFF), (0, 0xFF)), &[])];
    assert_eq!(
        read(&workbook(&SELF, &huge), &mut Budget::unlimited()),
        None
    );
    let bytes = workbook(&SELF, &sample_series());
    for end in 0..bytes.len() {
        read(&bytes[..end], &mut Budget::unlimited());
    }
}

#[test]
fn the_chart_counts_against_the_budget() {
    let bytes = workbook(&SELF, &sample_series());
    let mut small = Budget::new(&crate::Limits {
        max_memory_bytes: 256,
        ..crate::Limits::default()
    });
    assert_eq!(read(&bytes, &mut small), None);
}

#[test]
fn every_point_of_a_cell_referred_to_many_times_counts_against_the_budget() {
    let repeated = vec![reference(0, 0, 2); 8000].join(&UNION);
    let series = vec![one_series(&[], "A", &repeated, &[])];
    let bytes = workbook(&SELF, &series);
    let chart = read(&bytes, &mut Budget::unlimited()).unwrap();
    assert_eq!(chart.series[0].values.len(), 8000);
    let limits = crate::Limits {
        max_memory_bytes: 64 * 1024,
        ..crate::Limits::default()
    };
    assert!(
        read(
            &workbook(&SELF, &sample_series()),
            &mut Budget::new(&limits)
        )
        .is_some()
    );
    assert_eq!(read(&bytes, &mut Budget::new(&limits)), None);
}

#[test]
fn many_series_records_count_against_the_budget() {
    let mut sheet = record(BOF, &[0, 6, 0x20, 0, 0, 0, 0, 0]);
    for _ in 0..20_000 {
        sheet.extend(record(SERIES, &[]));
    }
    sheet.extend(record(EOF, &[]));
    let limits = crate::Limits {
        max_memory_bytes: 64 * 1024,
        ..crate::Limits::default()
    };
    assert!(Plot::read(&sheet, 0, &mut Budget::unlimited()).is_some());
    assert!(Plot::read(&sheet, 0, &mut Budget::new(&limits)).is_none());
}

#[test]
fn a_cell_with_a_built_in_date_format_shows_the_date_from_the_workbook_epoch() {
    let mut globals = Globals {
        sheets: Vec::new(),
        active: 0,
        from_1904: false,
        strings: Vec::new(),
        books: Vec::new(),
        externs: Vec::new(),
        cell_formats: vec![14, 17],
        codes: HashMap::new(),
    };
    assert_eq!(globals.format(45_292.0, 0), "2024-01-01");
    assert_eq!(globals.format(45_292.0, 1), "Jan-24");
    globals.from_1904 = true;
    assert_eq!(globals.format(45_292.0, 0), "2028-01-02");
    let mut stream = record(BOF, &[0, 6, 5, 0, 0, 0, 0, 0]);
    stream.extend(record(DATE_MODE, &1u16.to_le_bytes()));
    stream.extend(record(EOF, &[]));
    assert!(
        Globals::read(&stream, &mut Budget::unlimited())
            .unwrap()
            .from_1904
    );
}

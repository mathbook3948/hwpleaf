use super::*;

#[test]
fn a_serial_date_is_written_by_its_format_section() {
    let cases = [
        (45_292.0, "yyyy-mm-dd", "2024-01-01"),
        (45_292.0, "yyyy\\-mm\\-dd", "2024-01-01"),
        (45_292.0, "m/d/yyyy", "1/1/2024"),
        (45_292.0, "mm-dd-yy", "01-01-24"),
        (45_292.0, "d-mmm-yy", "1-Jan-24"),
        (45_292.0, "mmmm yyyy", "January 2024"),
        (45_292.0, "mmmmm", "J"),
        (45_292.0, "dddd", "Monday"),
        (45_292.0, "ddd", "Mon"),
        (45_292.0, "yyyy\"년\" m\"월\"", "2024년 1월"),
        (45_292.0, "yyyy년 m월 d일", "2024년 1월 1일"),
        (45_292.0, "[$-412]yyyy-mm-dd", "2024-01-01"),
        (45_292.75, "h:mm", "18:00"),
        (45_292.75, "h:mm AM/PM", "6:00 PM"),
        (45_292.0, "h:mm A/P", "12:00 A"),
        (45_292.75, "h:mm am/pm", "6:00 pm"),
        (45_292.0, "h:mm a/p", "12:00 a"),
        (0.5, "hh:mm:ss", "12:00:00"),
        (
            45_292.999_999_9,
            "yyyy-mm-dd hh:mm:ss",
            "2024-01-02 00:00:00",
        ),
        (45_292.0, "mm:ss", "00:00"),
        (1.0, "yyyy-mm-dd dddd", "1900-01-01 Sunday"),
        (59.0, "yyyy-mm-dd", "1900-02-28"),
        (60.0, "yyyy-mm-dd", "1900-02-29"),
        (61.0, "yyyy-mm-dd", "1900-03-01"),
        (2_958_465.0, "yyyy-mm-dd", "9999-12-31"),
    ];
    for (value, section, expected) in cases {
        assert_eq!(
            date(value, section, false).as_deref(),
            Some(expected),
            "{value} {section}"
        );
    }
}

#[test]
fn a_workbook_counting_from_1904_starts_four_years_later() {
    assert_eq!(date(0.0, "yyyy-mm-dd", true).as_deref(), Some("1904-01-01"));
    assert_eq!(
        date(43_830.0, "yyyy-mm-dd", true).as_deref(),
        Some("2024-01-01")
    );
}

#[test]
fn a_section_or_value_that_is_no_date_gives_none() {
    for section in [
        "General",
        "0.0",
        "#,##0",
        "[h]:mm",
        "\"total\"",
        "yyyy@",
        "[Red]yyyy",
        "hh:mm:ss.00",
    ] {
        assert_eq!(date(45_292.0, section, false), None, "{section}");
    }
    for value in [
        -1.0,
        2_958_465.999_999_9,
        2_958_466.0,
        f64::NAN,
        f64::INFINITY,
    ] {
        assert_eq!(date(value, "yyyy-mm-dd", false), None, "{value}");
    }
}

#[test]
fn a_section_longer_than_excel_allows_gives_none() {
    let long = "d-".repeat(128);
    assert_eq!(date(45_292.0, &long, false), None);
    assert!(date(45_292.0, &long[..254], false).is_some());
}

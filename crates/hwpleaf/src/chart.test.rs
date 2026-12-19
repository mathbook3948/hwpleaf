use super::*;
use crate::fixture::compound_streams;

const SPACE: &str = "xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"";

fn space(chart: &str) -> String {
    format!("<c:chartSpace {SPACE}><c:chart>{chart}</c:chart></c:chartSpace>")
}

fn points(values: &[&str]) -> String {
    values
        .iter()
        .enumerate()
        .map(|(index, value)| format!("<c:pt idx=\"{index}\"><c:v>{value}</c:v></c:pt>"))
        .collect()
}

fn series(name: &str, categories: &[&str], format: &str, values: &[&str]) -> String {
    format!(
        "<c:ser><c:tx><c:strRef><c:strCache><c:pt idx=\"0\"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:strCache>{}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache><c:formatCode>{format}</c:formatCode>{}</c:numCache></c:numRef></c:val></c:ser>",
        points(categories),
        points(values)
    )
}

fn title(text: &str) -> String {
    format!(
        "<c:title><c:tx><c:rich><a:p><a:r><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx></c:title>"
    )
}

fn read_chart(xml: &str) -> Chart {
    read(xml.as_bytes(), 64, &mut Budget::unlimited()).unwrap()
}

fn values(chart: &Chart) -> Vec<Vec<&str>> {
    chart
        .series
        .iter()
        .map(|one| one.values.iter().map(|(_, value)| value.as_str()).collect())
        .collect()
}

#[test]
fn a_chart_reads_its_title_and_the_points_cached_in_each_series() {
    let plot = format!(
        "<c:plotArea><c:barChart>{}{}</c:barChart></c:plotArea>",
        series("A", &["x", "y"], "General", &["1", "2"]),
        series("B", &["x", "y"], "General", &["3", "4"])
    );
    let chart = read_chart(&space(&(title("Sales  by\nyear") + &plot)));
    assert_eq!(chart.title, "Sales by year");
    let names: Vec<&str> = chart.series.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["A", "B"]);
    assert_eq!(
        chart.series[0].categories,
        [(0, "x".to_string()), (1, "y".to_string())]
    );
    assert_eq!(values(&chart), [["1", "2"], ["3", "4"]]);
}

#[test]
fn a_cached_number_drops_the_noise_past_fifteen_digits_and_a_percent_format_is_applied() {
    let plot = format!(
        "<c:plotArea><c:barChart>{}{}{}</c:barChart></c:plotArea>",
        series(
            "g",
            &["a", "b"],
            "General",
            &["0.24539999999999998", "1E-3"]
        ),
        series("p", &["a", "b"], "0%", &["0.58630000000000004", "1"]),
        series("q", &["a", "b"], "0.0%", &["0.58630000000000004", "x"])
    );
    let chart = read_chart(&space(&plot));
    assert_eq!(
        values(&chart),
        [["0.2454", "0.001"], ["59%", "100%"], ["58.6%", "x"]]
    );
}

#[test]
fn a_category_of_several_levels_prefixes_each_leaf_with_its_groups() {
    let levels = format!(
        "<c:lvl>{}</c:lvl><c:lvl><c:pt idx=\"0\"><c:v>2023</c:v></c:pt><c:pt idx=\"2\"><c:v>2024</c:v></c:pt></c:lvl>",
        points(&["H1", "H2", "H1"])
    );
    let plot = format!(
        "<c:plotArea><c:lineChart><c:ser><c:cat><c:multiLvlStrRef><c:multiLvlStrCache>{levels}</c:multiLvlStrCache></c:multiLvlStrRef></c:cat></c:ser></c:lineChart></c:plotArea>"
    );
    let chart = read_chart(&space(&plot));
    let labels: Vec<&str> = chart.series[0]
        .categories
        .iter()
        .map(|(_, label)| label.as_str())
        .collect();
    assert_eq!(labels, ["2023 / H1", "H2", "2024 / H1"]);
}

#[test]
fn the_category_axis_titles_the_labels_and_a_deleted_axis_shows_no_title() {
    let plot = format!(
        "<c:plotArea><c:barChart>{}</c:barChart><c:catAx>{}</c:catAx><c:valAx>{}</c:valAx><c:valAx><c:delete val=\"1\"/>{}</c:valAx></c:plotArea>",
        series("A", &["x"], "General", &["1"]),
        title("Year"),
        title("Won"),
        title("Hidden")
    );
    let chart = read_chart(&space(&plot));
    assert_eq!(chart.across, "Year");
    assert_eq!(chart.axes, [(ChartAxis::Value, "Won".to_string())]);
}

#[test]
fn a_part_that_is_not_a_chart_space_is_no_chart() {
    let budget = &mut Budget::unlimited();
    assert_eq!(read(b"<c:chart/>", 64, budget), None);
    assert_eq!(read(b"not xml", 64, budget), None);
}

#[test]
fn an_ole_storage_gives_the_chart_it_keeps_after_its_length_or_without_it() {
    let xml = space(&title("T"));
    let storage = compound_streams(&[
        ("Contents", b"own chart data"),
        (CHART_STREAM, xml.as_bytes()),
    ]);
    let mut prefixed = u32::try_from(storage.len()).unwrap().to_le_bytes().to_vec();
    prefixed.extend(&storage);
    for bytes in [&storage, &prefixed] {
        let chart = from_storage(bytes, usize::MAX, 64, &mut Budget::unlimited()).unwrap();
        assert_eq!(chart.title, "T");
    }
    let own_only = compound_streams(&[("Contents", b"own chart data")]);
    assert_eq!(
        from_storage(&own_only, usize::MAX, 64, &mut Budget::unlimited()),
        None
    );
}

#[test]
fn a_plain_number_format_rounds_half_away_from_zero_and_groups_thousands() {
    let cases = [
        (22.456_685_165_713_3, "0.0", "22.5"),
        (13_534.0, "#,##0", "13,534"),
        (999_999.995, "#,##0.00", "1,000,000.00"),
        (0.125, "0.00", "0.13"),
        (0.245, "0%", "25%"),
        (5.0, "0.0_ ", "5.0"),
        (0.4, "0", "0"),
        (0.6, "0", "1"),
        (1e-7, "0.00", "0.00"),
        (-1.25, "0.0", "-1.3"),
        (-0.04, "0.0", "-0.0"),
        (-0.0, "0.0", "0.0"),
        (-1.25, "0.0;(0.0)", "(1.3)"),
        (-1_234.0, "#,##0_);(#,##0)", "(1,234)"),
        (1_234.0, "#,##0_);(#,##0)", "1,234"),
        (-1_234.0, "#,##0;\\-#,##0", "-1,234"),
        (-0.5, "0%;-0%", "-50%"),
        (0.5, "0.0\\%", "0.5"),
        (-1.25, "0.0;[Red]0.0", "-1.25"),
        (0.0, "0;-0;\"-\"", "0"),
        (
            1.5,
            "0.000000000000000000000000000000",
            "1.500000000000000000000000000000",
        ),
        (1.5, "0.0000000000000000000000000000000", "1.5"),
        (1.234_5, "0.0#", "1.2345"),
        (0.300_000_000_000_000_04, "General", "0.3"),
        (1e20, "0", "100000000000000000000"),
    ];
    for (value, format, expected) in cases {
        assert_eq!(
            formatted(value, format, false),
            expected,
            "{value} {format}"
        );
    }
}

#[test]
fn a_date_category_shows_its_format_from_the_chart_epoch_or_its_point() {
    let categories = "<c:cat><c:numRef><c:numCache><c:formatCode>yyyy\\-mm</c:formatCode><c:pt idx=\"0\"><c:v>45292</c:v></c:pt><c:pt idx=\"1\" formatCode=\"d-mmm\"><c:v>45323</c:v></c:pt></c:numCache></c:numRef></c:cat>";
    let one = format!(
        "<c:ser>{categories}<c:val><c:numRef><c:numCache><c:formatCode>General</c:formatCode>{}</c:numCache></c:numRef></c:val></c:ser>",
        points(&["1", "2"])
    );
    let plot = format!("<c:plotArea><c:lineChart>{one}</c:lineChart></c:plotArea>");
    let labels = |chart: &Chart| -> Vec<String> {
        chart.series[0]
            .categories
            .iter()
            .map(|(_, label)| label.clone())
            .collect()
    };
    let chart = read_chart(&space(&plot));
    assert_eq!(labels(&chart), ["2024-01", "1-Feb"]);
    let from_1904 = format!(
        "<c:chartSpace {SPACE}><c:date1904 val=\"1\"/><c:chart>{plot}</c:chart></c:chartSpace>"
    );
    assert_eq!(labels(&read_chart(&from_1904)), ["2028-01", "2-Feb"]);
}

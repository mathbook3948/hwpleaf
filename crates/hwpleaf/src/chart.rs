use crate::budget::Budget;
use crate::cfb;
use crate::cfb::Compound;
use crate::source::Chart;
use crate::source::ChartAxis;
use crate::source::ChartSeries;
use crate::xml::Element;
use crate::xml::Ns;
use crate::xml::Tree;

mod biff;
mod dates;
mod legacy;

type StreamReader = fn(&[u8], &mut Budget) -> Option<Chart>;

const CHART_STREAM: &str = "OOXMLChartContents";
const LEGACY_STREAM: &str = "Contents";
const WORKBOOK_STREAM: &str = "Workbook";
const OLDER_STREAMS: [(&str, StreamReader); 2] =
    [(LEGACY_STREAM, legacy::read), (WORKBOOK_STREAM, biff::read)];
const STORAGE_PREFIX: usize = 4;
const KEEP_BLANK: [&str; 2] = ["t", "v"];
const REFERENCES: [&str; 5] = ["strRef", "numRef", "multiLvlStrRef", "strLit", "numLit"];
const NUMBERS: [&str; 2] = ["numCache", "numLit"];
const SIGNIFICANT_DIGITS: usize = 15;
const GROUPING: &str = "#,##";
const MAX_PLACES: usize = 30;

/// The chart that an OLE storage keeps as DrawingML in its `OOXMLChartContents` stream, as
/// Hancom Office 2018 and later save one, or else the data sheet of the older chart in its
/// `Contents` stream, or else the chart that an embedded workbook shows, or `None` when it
/// keeps none of them or the chart cannot be read. The storage
/// may start with a four-byte length before the compound file.
pub(crate) fn from_storage(
    bytes: &[u8],
    max_bytes: usize,
    max_depth: usize,
    budget: &mut Budget,
) -> Option<Chart> {
    let data = if cfb::is_compound(bytes) {
        bytes
    } else {
        bytes.get(STORAGE_PREFIX..)?
    };
    let compound = Compound::open(data)?;
    if let Some(index) = compound.find(&[CHART_STREAM]) {
        let xml = compound.read(index, max_bytes)?;
        if !budget.bytes(xml.len()) {
            return None;
        }
        return read(&xml, max_depth, budget);
    }
    for (stream, reader) in OLDER_STREAMS {
        let Some(index) = compound.find(&[stream]) else {
            continue;
        };
        let contents = compound.read(index, max_bytes)?;
        if !budget.bytes(contents.len()) {
            return None;
        }
        if let Some(chart) = reader(&contents, budget) {
            return Some(chart);
        }
    }
    None
}

/// The chart that a DrawingML `chartSpace` part describes, or `None` when the part is not one
/// or the budget runs out while reading it.
pub(crate) fn read(xml: &[u8], max_depth: usize, budget: &mut Budget) -> Option<Chart> {
    let tree = Tree::parse(xml, max_depth, budget, &KEEP_BLANK).ok()?;
    let root = tree.root()?;
    if !root.is(Ns::Chart, "chartSpace") {
        return None;
    }
    let from_1904 = root.child(Ns::Chart, "date1904").is_some_and(is_on);
    let chart = root.child(Ns::Chart, "chart")?;
    let title = chart
        .child(Ns::Chart, "title")
        .map(|title| title_text(title, from_1904))
        .unwrap_or_default();
    let plot_area = chart.child(Ns::Chart, "plotArea");
    let (across, axes) = axes(plot_area, from_1904);
    let mut series = Vec::new();
    let plotted = plot_area
        .into_iter()
        .flat_map(Element::elements)
        .filter(|plot| plot.ns() == Ns::Chart && plot.name().ends_with("Chart"))
        .flat_map(Element::elements)
        .filter(|element| element.is(Ns::Chart, "ser"));
    for element in plotted {
        let one = read_series(element, from_1904);
        let heap = one.name.capacity().saturating_add(
            one.categories
                .iter()
                .chain(&one.values)
                .map(|(_, text)| text.capacity())
                .sum(),
        );
        let points = one.categories.len().saturating_add(one.values.len());
        let point_bytes = points.saturating_mul(size_of::<(u64, String)>());
        if !budget.node::<ChartSeries>(heap.saturating_add(point_bytes)) {
            return None;
        }
        series.push(one);
    }
    let heap = title
        .capacity()
        .saturating_add(across.capacity())
        .saturating_add(axes.iter().map(|(_, text)| text.capacity()).sum());
    if !budget.node::<Chart>(heap) {
        return None;
    }
    Some(Chart {
        title,
        across,
        series,
        axes,
    })
}

fn axes(plot_area: Option<Element<'_>>, from_1904: bool) -> (String, Vec<(ChartAxis, String)>) {
    let shown = plot_area
        .into_iter()
        .flat_map(Element::elements)
        .filter(|axis| axis.ns() == Ns::Chart && axis.name().ends_with("Ax"))
        .filter(|axis| !axis.child(Ns::Chart, "delete").is_some_and(is_on));
    let mut across = None;
    let mut others = Vec::new();
    let mut values: Vec<(bool, String)> = Vec::new();
    for axis in shown {
        let title = axis
            .child(Ns::Chart, "title")
            .map(|title| title_text(title, from_1904))
            .unwrap_or_default();
        match axis.name() {
            "catAx" | "dateAx" => {
                if across.is_none() {
                    across = Some(title);
                } else if !title.is_empty() {
                    others.push((ChartAxis::Category, title));
                }
            }
            "serAx" if !title.is_empty() => others.push((ChartAxis::Series, title)),
            "valAx" => {
                let horizontal = axis
                    .child(Ns::Chart, "axPos")
                    .and_then(|position| position.attribute("val"))
                    .is_some_and(|position| matches!(position, "b" | "t"));
                values.push((horizontal, title));
            }
            _ => {}
        }
    }
    if across.is_none()
        && let Some(at) = values.iter().position(|(horizontal, _)| *horizontal)
    {
        across = Some(values.remove(at).1);
    }
    let mut axes: Vec<(ChartAxis, String)> = values
        .into_iter()
        .map(|(_, title)| title)
        .filter(|title| !title.is_empty())
        .map(|title| (ChartAxis::Value, title))
        .collect();
    axes.append(&mut others);
    (across.unwrap_or_default(), axes)
}

fn is_on(element: Element<'_>) -> bool {
    matches!(element.attribute("val"), None | Some("1" | "true" | "on"))
}

fn read_series(element: Element<'_>, from_1904: bool) -> ChartSeries {
    crate::work::add(1);
    let name = element
        .child(Ns::Chart, "tx")
        .and_then(|text| first_value(text, from_1904))
        .map(|name| collapsed(&name))
        .unwrap_or_default();
    let source = |first: &str, second: &str| {
        element
            .child(Ns::Chart, first)
            .or_else(|| element.child(Ns::Chart, second))
            .map(|values| indexed_values(values, from_1904))
            .unwrap_or_default()
    };
    ChartSeries {
        name,
        categories: source("cat", "xVal"),
        values: source("val", "yVal"),
    }
}

fn title_text(title: Element<'_>, from_1904: bool) -> String {
    let Some(text) = title.child(Ns::Chart, "tx") else {
        return String::new();
    };
    match text.child(Ns::Chart, "rich") {
        Some(rich) => paragraphs_text(rich),
        None => first_value(text, from_1904)
            .map(|value| collapsed(&value))
            .unwrap_or_default(),
    }
}

fn first_value(container: Element<'_>, from_1904: bool) -> Option<String> {
    match indexed_values(container, from_1904).into_iter().next() {
        Some((_, value)) => Some(value),
        None => container.child(Ns::Chart, "v").map(Element::text),
    }
}

fn indexed_values(container: Element<'_>, from_1904: bool) -> Vec<(u64, String)> {
    let Some(reference) = container
        .elements()
        .find(|element| element.ns() == Ns::Chart && REFERENCES.contains(&element.name()))
    else {
        return Vec::new();
    };
    let cache = match reference.name() {
        "strLit" | "numLit" => Some(reference),
        _ => reference
            .elements()
            .find(|element| element.ns() == Ns::Chart && element.name().ends_with("Cache")),
    };
    match cache {
        Some(cache) if cache.name() == "multiLvlStrCache" => levelled_values(cache),
        Some(cache) if NUMBERS.contains(&cache.name()) => {
            let format = cache
                .child(Ns::Chart, "formatCode")
                .map(Element::text)
                .unwrap_or_default();
            points(cache)
                .filter_map(|(index, point)| {
                    let value = point.child(Ns::Chart, "v")?.text();
                    let format = point.attribute("formatCode").unwrap_or(&format);
                    Some((index, number(&value, format, from_1904)))
                })
                .collect()
        }
        other => other.map(points_of).unwrap_or_default(),
    }
}

fn number(value: &str, format: &str, from_1904: bool) -> String {
    let Some(parsed) = value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|parsed| parsed.is_finite())
    else {
        return value.to_string();
    };
    formatted(parsed, format, from_1904)
}

fn formatted(value: f64, format: &str, from_1904: bool) -> String {
    let mut sections = format.split(';');
    let first_section = sections.next().unwrap_or_default();
    let Some(first) = section_format(first_section, false) else {
        return dates::date(value, first_section, from_1904)
            .unwrap_or_else(|| significant(value).to_string());
    };
    let negative = sections.next().map(|section| section_format(section, true));
    match negative {
        Some(Some(own)) if value < 0.0 => own.text(-value),
        Some(None) if value < 0.0 => significant(value).to_string(),
        _ => first.text(value),
    }
}

fn significant(value: f64) -> f64 {
    format!("{value:.*e}", SIGNIFICANT_DIGITS - 1)
        .parse()
        .unwrap_or(value)
}

struct PlainFormat {
    places: usize,
    grouped: bool,
    percent: bool,
    before: &'static str,
    after: &'static str,
}

impl PlainFormat {
    fn text(&self, value: f64) -> String {
        let shown = if self.percent { value * 100.0 } else { value };
        let mut text = String::from(self.before);
        text.push_str(&fixed(shown, self.places, self.grouped));
        if self.percent {
            text.push('%');
        }
        text.push_str(self.after);
        text
    }
}

fn section_format(section: &str, negative: bool) -> Option<PlainFormat> {
    let mut kept = String::new();
    let mut characters = section.chars();
    while let Some(character) = characters.next() {
        match character {
            '_' => {
                characters.next();
            }
            '\\' => match characters.next() {
                Some('-') => kept.push('-'),
                _ => return None,
            },
            ' ' => {}
            other => kept.push(other),
        }
    }
    let mut body = kept.as_str();
    let mut before = "";
    let mut after = "";
    if negative {
        if let Some(inner) = body
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix(')'))
        {
            (body, before, after) = (inner, "(", ")");
        } else if let Some(inner) = body.strip_prefix('-') {
            (body, before) = (inner, "-");
        }
    }
    let (body, percent) = match body.strip_suffix('%') {
        Some(body) => (body, true),
        None => (body, false),
    };
    let (body, grouped) = match body.strip_prefix(GROUPING) {
        Some(body) => (body, true),
        None => (body, false),
    };
    let places = match body.strip_prefix('0')? {
        "" => 0,
        fraction => {
            let zeros = fraction.strip_prefix('.')?;
            if zeros.is_empty()
                || zeros.len() > MAX_PLACES
                || !zeros.bytes().all(|byte| byte == b'0')
            {
                return None;
            }
            zeros.len()
        }
    };
    Some(PlainFormat {
        places,
        grouped,
        percent,
        before,
        after,
    })
}

fn fixed(value: f64, places: usize, grouped: bool) -> String {
    let scientific = format!("{:.*e}", SIGNIFICANT_DIGITS - 1, value.abs());
    let parsed = scientific
        .split_once('e')
        .and_then(|(mantissa, exponent)| Some((mantissa, exponent.parse::<i32>().ok()?)));
    let Some((mantissa, exponent)) = parsed else {
        return significant(value).to_string();
    };
    let mut digits: Vec<u8> = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|byte| byte - b'0')
        .collect();
    let whole = exponent.saturating_add(1);
    if whole < 0 {
        let zeros = usize::try_from(whole.unsigned_abs()).unwrap_or(usize::MAX);
        digits.splice(0..0, std::iter::repeat_n(0, zeros));
    }
    let mut whole = usize::try_from(whole.max(0)).unwrap_or(usize::MAX);
    let keep = whole.saturating_add(places);
    if digits.len() > keep {
        let up = digits[keep] >= 5;
        digits.truncate(keep);
        if up && increment(&mut digits) {
            digits.insert(0, 1);
            whole += 1;
        }
    }
    digits.resize(whole + places, 0);
    let (integer, fraction) = digits.split_at(whole);
    let start = integer
        .iter()
        .position(|digit| *digit != 0)
        .unwrap_or(integer.len());
    let integer = &integer[start..];
    let mut text = String::new();
    if value < 0.0 {
        text.push('-');
    }
    if integer.is_empty() {
        text.push('0');
    }
    for (index, digit) in integer.iter().enumerate() {
        if grouped && index > 0 && (integer.len() - index) % 3 == 0 {
            text.push(',');
        }
        text.push(char::from(b'0' + digit));
    }
    if !fraction.is_empty() {
        text.push('.');
        text.extend(fraction.iter().map(|digit| char::from(b'0' + digit)));
    }
    text
}

fn increment(digits: &mut [u8]) -> bool {
    for digit in digits.iter_mut().rev() {
        if *digit == 9 {
            *digit = 0;
        } else {
            *digit += 1;
            return false;
        }
    }
    true
}

fn levelled_values(cache: Element<'_>) -> Vec<(u64, String)> {
    let levels: Vec<Element<'_>> = cache
        .elements()
        .filter(|element| element.is(Ns::Chart, "lvl"))
        .collect();
    let Some((inner, outer)) = levels.split_first() else {
        return Vec::new();
    };
    let mut leaves = points_of(*inner);
    leaves.sort_by_key(|(index, _)| *index);
    let mut prefixes: Vec<Vec<String>> = vec![Vec::new(); leaves.len()];
    for level in outer.iter().rev() {
        for (index, label) in points_of(*level) {
            crate::work::add(1);
            let first = leaves.partition_point(|(leaf, _)| *leaf < index);
            if let Some(prefix) = prefixes.get_mut(first) {
                prefix.push(label);
            }
        }
    }
    leaves
        .into_iter()
        .zip(prefixes)
        .map(|((index, leaf), mut prefix)| {
            prefix.push(leaf);
            (index, prefix.join(" / "))
        })
        .collect()
}

fn points<'t>(container: Element<'t>) -> impl Iterator<Item = (u64, Element<'t>)> {
    container
        .elements()
        .filter(|element| element.is(Ns::Chart, "pt"))
        .filter_map(|point| {
            crate::work::add(1);
            Some((point.attribute("idx")?.trim().parse().ok()?, point))
        })
}

fn points_of(container: Element<'_>) -> Vec<(u64, String)> {
    points(container)
        .filter_map(|(index, point)| Some((index, point.child(Ns::Chart, "v")?.text())))
        .collect()
}

fn paragraphs_text(container: Element<'_>) -> String {
    container
        .elements()
        .filter(|element| element.is(Ns::Drawing, "p"))
        .map(|paragraph| {
            let mut text = String::new();
            run_text(paragraph, &mut text);
            collapsed(&text)
        })
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn run_text(element: Element<'_>, text: &mut String) {
    for child in element.elements() {
        if child.is(Ns::Drawing, "t") {
            text.push_str(&child.text());
        } else {
            run_text(child, text);
        }
    }
}

fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "chart.test.rs"]
mod tests;

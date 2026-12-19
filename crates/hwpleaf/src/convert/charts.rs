use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::HashMap;

use crate::convert::Converter;
use crate::model::Block;
use crate::model::Cell;
use crate::model::Inline;
use crate::model::Paragraph;
use crate::model::Role;
use crate::model::Row;
use crate::model::Table;
use crate::model::TextStyle;
use crate::source::Chart;
use crate::source::ChartAxis;
use crate::source::ChartSeries;

const MAX_CHART_CELLS: usize = 100_000;

impl Converter<'_> {
    /// A chart as its title in bold, a table of its series by category, and the titles of its
    /// other axes as labelled lines.
    pub(super) fn chart(&mut self, chart: &Chart, out: &mut Vec<Block>) {
        if !chart.title.is_empty() {
            let title = text(
                &chart.title,
                TextStyle {
                    bold: true,
                    ..TextStyle::default()
                },
            );
            self.block(out, paragraph(vec![title]));
        }
        let mut others: Vec<(ChartAxis, &str)> = chart
            .axes
            .iter()
            .map(|(axis, title)| (*axis, title.as_str()))
            .collect();
        if !chart.series.is_empty() {
            let table = self.series_table(&chart.series, &chart.across);
            self.block(out, Block::Table(table));
        } else if !chart.across.is_empty() {
            others.insert(0, (ChartAxis::Category, &chart.across));
        }
        for (axis, title) in others {
            let label = match axis {
                ChartAxis::Category => "Category axis:",
                ChartAxis::Value => "Value axis:",
                ChartAxis::Series => "Series axis:",
            };
            let line = vec![
                text(
                    label,
                    TextStyle {
                        italic: true,
                        ..TextStyle::default()
                    },
                ),
                text(&format!(" {title}"), TextStyle::default()),
            ];
            self.block(out, paragraph(line));
        }
    }

    fn series_table(&mut self, series: &[ChartSeries], across: &str) -> Table {
        let mut labels: BTreeMap<u64, &str> = BTreeMap::new();
        let mut indices: BTreeSet<u64> = BTreeSet::new();
        let mut columns: Vec<HashMap<u64, &str>> = Vec::new();
        for one in series {
            for (index, label) in &one.categories {
                crate::work::add(1);
                indices.insert(*index);
                if !label.is_empty() {
                    labels.entry(*index).or_insert(label);
                }
            }
            let mut column = HashMap::new();
            for (index, value) in &one.values {
                crate::work::add(1);
                indices.insert(*index);
                column.entry(*index).or_insert(value.as_str());
            }
            columns.push(column);
        }
        let names: Vec<String> = series
            .iter()
            .enumerate()
            .map(|(number, one)| {
                if one.name.is_empty() {
                    format!("Series {}", number.saturating_add(1))
                } else {
                    one.name.clone()
                }
            })
            .collect();
        let row_limit = (MAX_CHART_CELLS / series.len().saturating_add(1)).max(1);
        let header = std::iter::once(across).chain(names.iter().map(String::as_str));
        let mut rows = vec![self.row(header)];
        for index in indices.into_iter().take(row_limit) {
            let label = labels.get(&index).copied().unwrap_or_default();
            let values = columns
                .iter()
                .map(|column| column.get(&index).copied().unwrap_or_default());
            rows.push(self.row(std::iter::once(label).chain(values)));
        }
        Table { rows }
    }

    fn row<'t>(&mut self, texts: impl Iterator<Item = &'t str>) -> Row {
        let mut cells = Vec::new();
        for content in texts {
            let mut blocks = Vec::new();
            if !content.is_empty() {
                self.block(
                    &mut blocks,
                    paragraph(vec![text(content, TextStyle::default())]),
                );
            }
            if self.budget.node::<Cell>(content.len()) {
                cells.push(Cell {
                    blocks,
                    columns: 1,
                    rows: 1,
                });
            }
        }
        Row { cells }
    }
}

fn paragraph(inlines: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        role: Role::Body,
        inlines,
    })
}

fn text(text: &str, style: TextStyle) -> Inline {
    Inline::Text {
        text: text.to_string(),
        style,
    }
}

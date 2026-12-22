use std::borrow::Cow;
use std::mem;

use crate::budget::Budget;
use crate::covering::Covering;
use crate::model::Block;
use crate::model::Cell;
use crate::model::Inline;
use crate::model::Marker;
use crate::model::Paragraph;
use crate::model::Role;
use crate::model::Row;
use crate::model::Table;

use super::COPIES;
use super::Context;
use super::Mode;
use super::cell_list::CellList;
use super::inline::escape;
use super::inline::inline_text;
use super::labelled;

const MAX_GRID_COLUMNS: usize = 1024;

const MAX_COLUMNS: usize = 64;

const MAX_LABEL_CHARS: usize = 64;

const LINE_BREAK: &str = "<br>";

struct Placement {
    row: usize,
    column: usize,
    content: usize,
    origin: bool,
}

struct Content {
    text: String,
    label: bool,
}

fn placements(rows: &[Row], budget: &mut Budget) -> (Vec<Placement>, Vec<Content>) {
    let mut placements = Vec::new();
    let mut contents = Vec::new();
    let mut below: Vec<Option<(usize, usize)>> = Vec::new();
    for (row, cells) in rows.iter().enumerate() {
        crate::work::add(below.len().saturating_add(1));
        let occupied: Vec<bool> = below.iter().map(Option::is_some).collect();
        let mut previous = None;
        for (column, slot) in below.iter_mut().enumerate() {
            let owner = slot.map(|(owner, _)| owner);
            if let Some(content) = owner.filter(|owner| previous != Some(*owner)) {
                if !budget.node::<Placement>(0) {
                    return (placements, contents);
                }
                placements.push(Placement {
                    row,
                    column,
                    content,
                    origin: false,
                });
            }
            previous = owner;
            *slot = slot.and_then(|(owner, left)| {
                left.checked_sub(1)
                    .filter(|left| *left > 0)
                    .map(|left| (owner, left))
            });
        }
        while below.last().is_some_and(Option::is_none) {
            below.pop();
        }
        let mut column = 0usize;
        for cell in &cells.cells {
            while occupied.get(column).copied().unwrap_or(false) {
                column = column.saturating_add(1);
            }
            if column >= MAX_GRID_COLUMNS {
                break;
            }
            let owner = contents.len();
            let text = cell_text(cell);
            if !budget.node::<Content>(text.len().saturating_mul(COPIES))
                || !budget.node::<Placement>(0)
            {
                return (placements, contents);
            }
            contents.push(Content {
                label: is_label(cell, &text),
                text,
            });
            placements.push(Placement {
                row,
                column,
                content: owner,
                origin: true,
            });
            let end = column.saturating_add(span(cell)).min(MAX_GRID_COLUMNS);
            let left = row_span(cell).saturating_sub(1);
            if left > 0 {
                if below.len() < end {
                    below.resize(end, None);
                }
                for slot in below.iter_mut().take(end).skip(column) {
                    if slot.is_none() {
                        *slot = Some((owner, left));
                    }
                }
            }
            column = end;
        }
    }
    placements.sort_by_key(|placement| (placement.row, placement.column));
    (placements, contents)
}

struct Grid {
    rows: Vec<Vec<String>>,
    columns: usize,
}

impl Grid {
    fn of(table: &[Row], budget: &mut Budget) -> Self {
        let (placements, mut contents) = placements(table, budget);
        let has_text = |placement: &Placement| {
            placement.origin
                && contents
                    .get(placement.content)
                    .is_some_and(|content| !content.text.is_empty())
        };
        let mut own = vec![false; table.len()];
        let mut starts = Vec::new();
        for placement in placements.iter().filter(|placement| has_text(placement)) {
            starts.push(placement.column);
            if let Some(row) = own.get_mut(placement.row) {
                *row = true;
            }
        }
        starts.sort_unstable();
        starts.dedup();
        let compact = |column: usize| {
            starts
                .partition_point(|start| *start <= column)
                .saturating_sub(1)
                .min(MAX_COLUMNS - 1)
        };
        let mut rows: Vec<Vec<String>> = vec![Vec::new(); table.len()];
        for placement in &placements {
            let Some(content) = contents.get_mut(placement.content) else {
                continue;
            };
            if content.text.is_empty()
                || !(placement.origin || content.label)
                || !own.get(placement.row).copied().unwrap_or(false)
            {
                continue;
            }
            let Some(slots) = rows.get_mut(placement.row) else {
                continue;
            };
            let index = compact(placement.column);
            if slots.len() <= index {
                let added = index.saturating_add(1).saturating_sub(slots.len());
                if !budget.bytes(added.saturating_mul(size_of::<String>())) {
                    break;
                }
                slots.resize(index + 1, String::new());
            }
            if !budget.bytes(content.text.len().saturating_add(4)) {
                break;
            }
            if let Some(slot) = slots.get_mut(index) {
                if !slot.is_empty() {
                    slot.push_str(LINE_BREAK);
                    slot.push_str(&content.text);
                } else if content.label {
                    slot.push_str(&content.text);
                } else {
                    *slot = mem::take(&mut content.text);
                }
            }
        }
        let rows = rows
            .into_iter()
            .zip(own)
            .filter_map(|(row, own)| own.then_some(row))
            .collect();
        Self {
            rows,
            columns: starts.len().min(MAX_COLUMNS),
        }
    }
}

pub(super) fn render_table(rows: &[Row], budget: &mut Budget) -> String {
    let grid = Grid::of(rows, budget);
    if grid.columns == 0 {
        return String::new();
    }
    let mut out = String::new();
    for (index, row) in grid.rows.iter().enumerate() {
        let columns = if index == 0 {
            grid.columns
        } else {
            row.len().max(1)
        };
        if index > 0 {
            out.push('\n');
        }
        push_line(&mut out, columns, |column| {
            row.get(column).map_or("", String::as_str)
        });
        if index == 0 {
            out.push('\n');
            push_line(&mut out, columns, |_| "---");
        }
    }
    out
}

fn push_line<'a>(out: &mut String, columns: usize, cell: impl Fn(usize) -> &'a str) {
    out.push_str("| ");
    for column in 0..columns {
        if column > 0 {
            out.push_str(" | ");
        }
        out.push_str(cell(column));
    }
    out.push_str(" |");
}

fn span(cell: &Cell) -> usize {
    usize::try_from(cell.columns)
        .unwrap_or(MAX_GRID_COLUMNS)
        .clamp(1, MAX_GRID_COLUMNS)
}

fn is_label(cell: &Cell, text: &str) -> bool {
    !text.contains(LINE_BREAK)
        && text.chars().count() <= MAX_LABEL_CHARS
        && cell.blocks.iter().all(|block| match block {
            Block::Paragraph(paragraph) => {
                !matches!(paragraph.role, Role::ListItem { .. })
                    && !shows_picture(&paragraph.inlines)
            }
            Block::Table(_) => false,
            _ => true,
        })
}

fn shows_picture(inlines: &[Inline]) -> bool {
    inlines.iter().any(|inline| match inline {
        Inline::Image { .. } => true,
        Inline::Link { inlines, .. } => shows_picture(inlines),
        _ => false,
    })
}

fn row_span(cell: &Cell) -> usize {
    usize::try_from(cell.rows).unwrap_or(usize::MAX).max(1)
}

fn cell_text(cell: &Cell) -> String {
    let context = Context {
        mode: Mode::Cell,
        indent: 0,
        in_link: false,
        covering: Covering::default(),
    };
    let mut out = String::new();
    let mut list = CellList::default();
    for (block, written) in joined_lines(&cell.blocks, context) {
        let part = match &*block {
            Block::Paragraph(paragraph) => match &paragraph.role {
                Role::ListItem { depth, marker } => {
                    let text = inline_text(&paragraph.inlines, context, false);
                    if text.is_empty() {
                        continue;
                    }
                    match marker {
                        Marker::Number(number) => list.push(*depth, Some(*number), &text),
                        Marker::Label(label) if !label.is_empty() => {
                            let label = escape(label, true, false);
                            list.push(*depth, None, &format!("{label} {text}"));
                        }
                        Marker::Bullet | Marker::Label(_) => list.push(*depth, None, &text),
                    }
                    continue;
                }
                Role::Body | Role::Heading { .. } => labelled(
                    &paragraph.role,
                    written.unwrap_or_else(|| inline_text(&paragraph.inlines, context, false)),
                    true,
                ),
            },
            Block::Table(table) => nested_table_html(table),
            Block::PageBreak
            | Block::PageWithin
            | Block::Running { .. }
            | Block::Hide { .. }
            | Block::MasterPages(_) => continue,
        };
        if part.is_empty() {
            continue;
        }
        let mut after_list = false;
        if !list.is_empty() {
            out.push_str(&mem::take(&mut list).finish());
            after_list = true;
        }
        if out.is_empty() {
            out = part;
        } else {
            if !after_list {
                out.push_str(LINE_BREAK);
            }
            out.push_str(&part);
        }
    }
    if !list.is_empty() {
        out.push_str(&list.finish());
    }
    out
}

fn joined_lines(blocks: &[Block], context: Context) -> Vec<(Cow<'_, Block>, Option<String>)> {
    let mut out = Vec::with_capacity(blocks.len());
    let mut run: Vec<(&Block, String)> = Vec::new();
    for block in blocks {
        let written = match block {
            Block::Paragraph(paragraph) if paragraph.role == Role::Body => {
                Some(inline_text(&paragraph.inlines, context, false))
            }
            _ => None,
        };
        match written {
            Some(written) if !written.is_empty() => run.push((block, written)),
            written => {
                flush_lines(&mut run, &mut out);
                out.push((Cow::Borrowed(block), written));
            }
        }
    }
    flush_lines(&mut run, &mut out);
    out
}

fn flush_lines<'a>(
    run: &mut Vec<(&'a Block, String)>,
    out: &mut Vec<(Cow<'a, Block>, Option<String>)>,
) {
    if run.len() < 2 {
        out.extend(
            run.drain(..)
                .map(|(only, written)| (Cow::Borrowed(only), Some(written))),
        );
        return;
    }
    let mut inlines = Vec::new();
    for (block, _) in run.drain(..) {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        if !inlines.is_empty() {
            inlines.push(Inline::LineBreak);
        }
        inlines.extend(trimmed(&paragraph.inlines).iter().cloned());
    }
    let joined = Block::Paragraph(Paragraph {
        role: Role::Body,
        inlines,
    });
    out.push((Cow::Owned(joined), None));
}

fn trimmed(inlines: &[Inline]) -> &[Inline] {
    let blank = |inline: &Inline| match inline {
        Inline::LineBreak => true,
        Inline::Text { text, .. } => text.trim().is_empty(),
        _ => false,
    };
    let start = inlines.iter().take_while(|inline| blank(inline)).count();
    let rest = inlines.get(start..).unwrap_or_default();
    let end = rest.len() - rest.iter().rev().take_while(|inline| blank(inline)).count();
    rest.get(..end).unwrap_or_default()
}

fn nested_table_html(table: &Table) -> String {
    let mut html = String::from("<table>");
    let mut has_text = false;
    for (index, row) in table.rows.iter().enumerate() {
        let tag = if index == 0 { "th" } else { "td" };
        let rows_left = table.rows.len().saturating_sub(index);
        html.push_str("<tr>");
        for cell in &row.cells {
            let text = cell_text(cell);
            has_text |= !text.is_empty();
            html.push('<');
            html.push_str(tag);
            let columns = span(cell);
            if columns > 1 {
                html.push_str(&format!(" colspan=\"{columns}\""));
            }
            let rows = row_span(cell).min(rows_left);
            if rows > 1 {
                html.push_str(&format!(" rowspan=\"{rows}\""));
            }
            html.push('>');
            html.push_str(&text);
            html.push_str("</");
            html.push_str(tag);
            html.push('>');
        }
        html.push_str("</tr>");
    }
    html.push_str("</table>");
    if has_text { html } else { String::new() }
}

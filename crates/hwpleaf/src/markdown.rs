use std::borrow::Cow;
use std::mem;

use crate::budget::Budget;
use crate::covering::Covering;
use crate::error::Error;
use crate::model::Block;
use crate::model::Cell;
use crate::model::Document;
use crate::model::Inline;
use crate::model::Marker;
use crate::model::Note;
use crate::model::Pages;
use crate::model::Paragraph;
use crate::model::Role;
use crate::model::RunningKind;
use crate::model::Table;
use crate::model::TextStyle;

use self::bare_url::github_links;
use self::cell_list::CellList;
use self::emphasis::Emphasis;
use self::emphasis::MARK_COUNT;
use self::emphasis::marks_of;

mod bare_url;
mod cell_list;
mod emphasis;

const MAX_GRID_COLUMNS: usize = 1024;
const MAX_COLUMNS: usize = 64;
const MAX_LABEL_CHARS: usize = 64;
const NOTE_INDENT: &str = "    ";
const COPIES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Block,
    Heading,
    Cell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Body,
    List,
    NestedList,
    Other,
}

#[derive(Clone, Copy, Debug)]
struct Context {
    mode: Mode,
    indent: usize,
    in_link: bool,
    covering: Covering,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece<'t> {
    Text {
        text: Cow<'t, str>,
        style: TextStyle,
    },
    Break,
    Atom(String),
    Math(String),
}

#[derive(Debug, Default)]
struct Layout {
    open: Vec<(u8, usize)>,
}

impl Layout {
    fn indent_for(&mut self, depth: u8) -> usize {
        while self.open.last().is_some_and(|(open, _)| *open >= depth) {
            self.open.pop();
        }
        self.open.last().map_or(0, |(_, column)| *column)
    }
}

#[derive(Debug, Default)]
struct Blocks {
    text: String,
    last: Option<Kind>,
}

impl Blocks {
    fn push(&mut self, block: &str, kind: Kind) {
        if !self.text.is_empty() {
            let separator = match (self.last, kind) {
                (Some(Kind::List | Kind::NestedList), Kind::List) => "\n",
                _ => "\n\n",
            };
            self.text.push_str(separator);
        }
        self.text.push_str(block);
        self.last = Some(kind);
    }

    fn take(&mut self) -> String {
        self.last = None;
        mem::take(&mut self.text)
    }

    fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

fn longest_backtick_run(text: &str) -> usize {
    let mut longest = 0usize;
    let mut current = 0usize;
    for character in text.chars() {
        if character == '`' {
            current = current.saturating_add(1);
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

const RUNNING_ALLOWANCE: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Default)]
struct Slots {
    header: [Option<usize>; 2],
    footer: [Option<usize>; 2],
    hide_header: bool,
    hide_footer: bool,
}

impl Slots {
    fn set(&mut self, kind: RunningKind, pages: Pages, index: usize) {
        let slots = match kind {
            RunningKind::Header => &mut self.header,
            RunningKind::Footer => &mut self.footer,
        };
        let (even, odd) = match pages {
            Pages::Both => (true, true),
            Pages::Even => (true, false),
            Pages::Odd => (false, true),
        };
        if even {
            slots[0] = Some(index);
        }
        if odd {
            slots[1] = Some(index);
        }
    }

    fn header_for(&self, number: usize) -> Option<usize> {
        if self.hide_header {
            None
        } else {
            self.header[number % 2]
        }
    }

    fn footer_for(&self, number: usize) -> Option<usize> {
        if self.hide_footer {
            None
        } else {
            self.footer[number % 2]
        }
    }
}

struct Page {
    text: String,
    slots: Slots,
}

#[derive(Default)]
struct Showings {
    templates: Vec<Option<Template>>,
    repeated: usize,
}

const SLOT: char = '\u{FDD0}';
const SLOT_TEXT: &str = "\u{FDD0}";

struct Template {
    text: String,
    numbered: bool,
    length: usize,
}

fn render_running(document: &Document, index: usize, budget: &mut Budget) -> Option<Template> {
    let running = document.running.get(index)?;
    crate::work::add(running.blocks.len());
    let numbered = running.numbered && !mentions_slot(&running.blocks);
    let mut lists = Layout::default();
    let mut blocks = Blocks::default();
    for block in &running.blocks {
        crate::work::add(1);
        if let Some((text, kind)) = render_block(block, &mut lists, budget) {
            blocks.push(&text, kind);
        }
    }
    let text = blocks.take();
    Some(Template {
        text,
        numbered,
        length: 0,
    })
}

fn mentions_slot(blocks: &[Block]) -> bool {
    blocks.iter().any(|block| match block {
        Block::Paragraph(paragraph) => {
            crate::work::add(1);
            let in_role = match &paragraph.role {
                Role::Heading {
                    label: Some(label), ..
                } => label.contains(SLOT),
                Role::ListItem {
                    marker: Marker::Label(label),
                    ..
                } => label.contains(SLOT),
                _ => false,
            };
            in_role || inlines_mention_slot(&paragraph.inlines)
        }
        Block::Table(table) => table
            .rows
            .iter()
            .flat_map(|row| &row.cells)
            .any(|cell| mentions_slot(&cell.blocks)),
        Block::PageBreak | Block::Running { .. } | Block::Hide { .. } => false,
    })
}

fn inlines_mention_slot(inlines: &[Inline]) -> bool {
    inlines.iter().any(|inline| {
        crate::work::add(1);
        match inline {
            Inline::Text { text, .. } => text.contains(SLOT),
            Inline::Link { target, inlines } => {
                target.contains(SLOT) || inlines_mention_slot(inlines)
            }
            Inline::Anchor(name) => name.contains(SLOT),
            Inline::Ruby { base, reading } => base.contains(SLOT) || reading.contains(SLOT),
            Inline::Math { latex, .. } => latex.contains(SLOT),
            Inline::Image { alt, target } => {
                alt.contains(SLOT) || target.as_deref().is_some_and(|t| t.contains(SLOT))
            }
            Inline::LineBreak | Inline::NoteRef(_) | Inline::PageNumber => false,
        }
    })
}

fn splice(template: &Template, number: usize, budget: &mut Budget) -> Option<String> {
    crate::work::add(template.text.len());
    if !budget.bytes(template.text.len().saturating_mul(COPIES)) {
        return None;
    }
    let shown = if template.numbered {
        number.to_string()
    } else {
        String::new()
    };
    Some(template.text.replace(SLOT, &shown))
}

pub(crate) fn render(document: &Document, budget: &mut Budget) -> Result<String, Error> {
    let mut lists = Layout::default();
    let pages = body_pages(document, &mut lists, budget);
    let mut out = Blocks::default();
    let shown = pages.iter().filter(|page| !page.text.is_empty()).count();
    let mut number = 0usize;
    let mut showings = Showings::default();
    let mut body = 0usize;
    for page in pages.iter().filter(|page| !page.text.is_empty()) {
        number = number.saturating_add(1);
        if shown > 1 {
            out.push(&format!("<!-- page {number} -->"), Kind::Other);
        }
        if let Some(text) = running_for(
            document,
            page.slots.header_for(number),
            number,
            body,
            &mut showings,
            budget,
        ) {
            out.push(
                &format!("<!-- header -->\n{text}\n<!-- /header -->"),
                Kind::Other,
            );
        }
        out.push(&page.text, Kind::Other);
        body = body.saturating_add(page.text.len());
        if let Some(text) = running_for(
            document,
            page.slots.footer_for(number),
            number,
            body,
            &mut showings,
            budget,
        ) {
            out.push(
                &format!("<!-- footer -->\n{text}\n<!-- /footer -->"),
                Kind::Other,
            );
        }
    }
    let mut result = out.take();
    let definitions = render_definitions(document, budget);
    if !definitions.is_empty() {
        if !result.is_empty() {
            result.push_str("\n\n");
        }
        result.push_str(&definitions);
    }
    if !result.is_empty() {
        result.push('\n');
    }
    budget.check()?;
    Ok(result)
}

fn running_for(
    document: &Document,
    index: Option<usize>,
    number: usize,
    body: usize,
    showings: &mut Showings,
    budget: &mut Budget,
) -> Option<String> {
    let index = index?;
    let first = showings.templates.get(index).is_none_or(Option::is_none);
    if first {
        let template = render_running(document, index, budget)?;
        if !budget.node::<Option<Template>>(0) {
            return None;
        }
        if showings.templates.len() <= index {
            showings
                .templates
                .resize_with(index.saturating_add(1), || None);
        }
        *showings.templates.get_mut(index)? = Some(template);
    }
    let template = showings.templates.get_mut(index)?.as_mut()?;
    if template.text.is_empty() {
        return None;
    }
    if !first
        && showings.repeated.saturating_add(template.length)
            > body.saturating_add(RUNNING_ALLOWANCE)
    {
        return None;
    }
    let text = splice(template, number, budget)?;
    if first {
        template.length = text.len();
    } else {
        showings.repeated = showings.repeated.saturating_add(text.len());
    }
    Some(text)
}

fn body_pages(document: &Document, lists: &mut Layout, budget: &mut Budget) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut current = Blocks::default();
    let mut has_content = false;
    let mut slots = Slots::default();
    for block in &document.blocks {
        match block {
            Block::PageBreak => {
                if has_content {
                    lists.open.clear();
                    pages.push(Page {
                        text: current.take(),
                        slots,
                    });
                    slots.hide_header = false;
                    slots.hide_footer = false;
                    has_content = false;
                }
                continue;
            }
            Block::Running {
                kind,
                pages: applies,
                index,
            } => {
                slots.set(*kind, *applies, *index);
                continue;
            }
            Block::Hide { header, footer } => {
                slots.hide_header |= *header;
                slots.hide_footer |= *footer;
                continue;
            }
            Block::Paragraph(_) | Block::Table(_) => {}
        }
        let Some((text, kind)) = render_block(block, lists, budget) else {
            if !budget.alive() {
                break;
            }
            continue;
        };
        current.push(&text, kind);
        has_content = true;
    }
    pages.push(Page {
        text: current.take(),
        slots,
    });
    pages
}

fn render_block(block: &Block, lists: &mut Layout, budget: &mut Budget) -> Option<(String, Kind)> {
    let rendered = match block {
        Block::Paragraph(paragraph) => render_paragraph(paragraph, lists),
        Block::Table(table) => {
            let text = render_table(table, budget);
            (!text.is_empty()).then_some((text, Kind::Other))
        }
        Block::PageBreak | Block::Running { .. } | Block::Hide { .. } => None,
    };
    if let Some((text, _)) = &rendered
        && !budget.bytes(text.len().saturating_mul(COPIES))
    {
        return None;
    }
    if rendered
        .as_ref()
        .is_some_and(|(_, kind)| !matches!(kind, Kind::List | Kind::NestedList))
    {
        lists.open.clear();
    }
    rendered
}

fn render_paragraph(paragraph: &Paragraph, lists: &mut Layout) -> Option<(String, Kind)> {
    match &paragraph.role {
        Role::Body => {
            let context = Context {
                mode: Mode::Block,
                indent: 0,
                in_link: false,
                covering: Covering::default(),
            };
            let text = inline_text(&paragraph.inlines, context, true);
            (!text.is_empty()).then_some((text, Kind::Body))
        }
        Role::Heading { .. } => {
            let context = Context {
                mode: Mode::Heading,
                indent: 0,
                in_link: false,
                covering: Covering::of(&paragraph.inlines),
            };
            let text = labelled(
                &paragraph.role,
                inline_text(&paragraph.inlines, context, false),
                false,
            );
            if text.is_empty() {
                return None;
            }
            let level = match paragraph.role {
                Role::Heading { level, .. } => level,
                _ => 1,
            };
            let hashes = "#".repeat(usize::from(level.clamp(1, 6)));
            Some((
                format!("{hashes} {}", guard_closing_hashes(text)),
                Kind::Other,
            ))
        }
        Role::ListItem { depth, marker } => {
            let below_parent = lists.open.last().is_some_and(|(open, _)| open < depth);
            let indent = " ".repeat(lists.indent_for(*depth));
            let prefix = marker_prefix(marker);
            let width = indent.chars().count() + content_column(marker);
            let context = Context {
                mode: Mode::Block,
                indent: width,
                in_link: false,
                covering: Covering::default(),
            };
            let line_start = !matches!(marker, Marker::Label(label) if !label.is_empty());
            let text = inline_text(&paragraph.inlines, context, line_start);
            if text.is_empty() {
                return None;
            }
            lists.open.push((*depth, width));
            let interrupts =
                below_parent && matches!(marker, Marker::Number(number) if *number != 1);
            let kind = if interrupts {
                Kind::NestedList
            } else {
                Kind::List
            };
            Some((format!("{indent}{prefix}{text}"), kind))
        }
    }
}

fn labelled(role: &Role, text: String, in_table: bool) -> String {
    match role {
        Role::Heading {
            label: Some(label), ..
        } if !text.is_empty() => format!("{} {text}", escape(label, in_table, false)),
        _ => text,
    }
}

fn content_column(marker: &Marker) -> usize {
    match marker {
        Marker::Number(number) => number.to_string().len() + 2,
        Marker::Bullet | Marker::Label(_) => 2,
    }
}

fn marker_prefix(marker: &Marker) -> String {
    match marker {
        Marker::Bullet => "- ".to_string(),
        Marker::Number(number) => format!("{number}. "),
        Marker::Label(label) if label.is_empty() => "- ".to_string(),
        Marker::Label(label) => format!("- {} ", escape(label, false, true)),
    }
}

fn guard_closing_hashes(text: String) -> String {
    let trimmed = text.trim_end_matches('#');
    if trimmed.len() == text.len() {
        return text;
    }
    if !trimmed.is_empty() && !trimmed.ends_with([' ', '\t']) {
        return text;
    }
    let run = text.get(trimmed.len()..).unwrap_or_default();
    format!("{trimmed}\\{run}")
}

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

fn placements(table: &Table, budget: &mut Budget) -> (Vec<Placement>, Vec<Content>) {
    let mut placements = Vec::new();
    let mut contents = Vec::new();
    let mut below: Vec<Option<(usize, usize)>> = Vec::new();
    for (row, cells) in table.rows.iter().enumerate() {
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
    fn of(table: &Table, budget: &mut Budget) -> Self {
        let (placements, mut contents) = placements(table, budget);
        let mut starts: Vec<usize> = placements
            .iter()
            .filter(|placement| placement.origin)
            .map(|placement| placement.column)
            .collect();
        starts.sort_unstable();
        starts.dedup();
        let compact = |column: usize| {
            starts
                .partition_point(|start| *start <= column)
                .saturating_sub(1)
                .min(MAX_COLUMNS - 1)
        };
        let mut rows: Vec<Vec<String>> = vec![Vec::new(); table.rows.len()];
        for placement in &placements {
            let Some(content) = contents.get_mut(placement.content) else {
                continue;
            };
            if content.text.is_empty() || !(placement.origin || content.label) {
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
                    slot.push_str("<br>");
                    slot.push_str(&content.text);
                } else if content.label {
                    slot.push_str(&content.text);
                } else {
                    *slot = mem::take(&mut content.text);
                }
            }
        }
        Self {
            rows,
            columns: starts.len().min(MAX_COLUMNS),
        }
    }
}

fn render_table(table: &Table, budget: &mut Budget) -> String {
    let grid = Grid::of(table, budget);
    if grid.columns == 0 {
        return String::new();
    }
    let mut lines = Vec::new();
    for (index, row) in grid.rows.iter().enumerate() {
        let mut cells: Vec<&str> = row.iter().map(String::as_str).collect();
        if index == 0 {
            cells.resize(grid.columns, "");
        } else if cells.is_empty() {
            cells.push("");
        }
        lines.push(format!("| {} |", cells.join(" | ")));
        if index == 0 {
            lines.push(format!("| {} |", vec!["---"; grid.columns].join(" | ")));
        }
    }
    lines.join("\n")
}

fn span(cell: &Cell) -> usize {
    usize::try_from(cell.columns)
        .unwrap_or(MAX_GRID_COLUMNS)
        .clamp(1, MAX_GRID_COLUMNS)
}

fn is_label(cell: &Cell, text: &str) -> bool {
    !text.contains("<br>")
        && text.chars().count() <= MAX_LABEL_CHARS
        && !cell.blocks.iter().any(|block| {
            matches!(
                block,
                Block::Table(_)
                    | Block::Paragraph(Paragraph {
                        role: Role::ListItem { .. },
                        ..
                    })
            )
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
    let mut after_list = false;
    for block in &cell.blocks {
        let part = match block {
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
                    inline_text(&paragraph.inlines, context, false),
                    true,
                ),
            },
            Block::Table(table) => nested_table_html(table),
            Block::PageBreak | Block::Running { .. } | Block::Hide { .. } => continue,
        };
        if part.is_empty() {
            continue;
        }
        if !list.is_empty() {
            out.push_str(&mem::take(&mut list).finish());
            after_list = true;
        }
        if out.is_empty() {
            out = part;
        } else {
            if !after_list {
                out.push_str("<br>");
            }
            out.push_str(&part);
        }
        after_list = false;
    }
    if !list.is_empty() {
        out.push_str(&list.finish());
    }
    out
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

fn render_definitions(document: &Document, budget: &mut Budget) -> String {
    let mut out = String::new();
    let mut previous_spanned_blocks = None;
    for (index, note) in document.notes.iter().enumerate() {
        if !budget.alive() {
            break;
        }
        let (text, spanned_blocks) = render_note(index, note, budget);
        if !budget.bytes(text.len()) {
            break;
        }
        if let Some(previous) = previous_spanned_blocks {
            out.push_str(if previous { "\n\n" } else { "\n" });
        }
        out.push_str(&text);
        previous_spanned_blocks = Some(spanned_blocks);
    }
    out
}

fn render_note(index: usize, note: &Note, budget: &mut Budget) -> (String, bool) {
    let label = format!("[^{}]:", index.saturating_add(1));
    let mut lists = Layout::default();
    let rendered = note
        .blocks
        .iter()
        .filter_map(|block| render_block(block, &mut lists, budget))
        .collect();
    definition(&label, rendered)
}

fn definition(label: &str, mut rendered: Vec<(String, Kind)>) -> (String, bool) {
    let spanned_blocks = rendered.len() > 1;
    let first = match rendered.first() {
        Some((_, Kind::Body)) => Some(rendered.remove(0).0),
        _ => None,
    };
    let mut rest = Blocks::default();
    for (text, kind) in &rendered {
        rest.push(text, *kind);
    }
    let rest_empty = rest.is_empty();
    let rest = rest.take();
    let text = match (first, rest_empty) {
        (Some(first), true) => format!("{label} {}", indent_lines(&first, true)),
        (Some(first), false) => format!(
            "{label} {}\n\n{}",
            indent_lines(&first, true),
            indent_lines(&rest, false)
        ),
        (None, true) => label.to_string(),
        (None, false) => format!("{label}\n{}", indent_lines(&rest, false)),
    };
    (text, spanned_blocks)
}

fn indent_lines(text: &str, skip_first: bool) -> String {
    text.split('\n')
        .enumerate()
        .map(|(index, line)| {
            if (index == 0 && skip_first) || line.is_empty() {
                line.to_string()
            } else {
                format!("{NOTE_INDENT}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn code_span(text: &str, in_table: bool) -> String {
    let ticks = "`".repeat(longest_backtick_run(text).saturating_add(1));
    let content = if in_table {
        text.replace('|', "\\|")
    } else {
        text.to_string()
    };
    let pad = if content.starts_with([' ', '`']) || content.ends_with([' ', '`']) {
        " "
    } else {
        ""
    };
    format!("{ticks}{pad}{content}{pad}{ticks}")
}

fn inline_text(inlines: &[Inline], context: Context, line_start: bool) -> String {
    let mut pieces = Vec::new();
    flatten(inlines, context, &mut pieces);
    trim_edges(&mut pieces);
    render_pieces(&pieces, context, line_start)
}

fn flatten<'t>(inlines: &'t [Inline], context: Context, pieces: &mut Vec<Piece<'t>>) {
    for inline in inlines {
        match inline {
            Inline::Text { text, style } => push_text(text, context.covering.strip(*style), pieces),
            Inline::LineBreak => pieces.push(Piece::Break),
            Inline::Ruby { base, reading } => {
                let in_table = context.mode == Mode::Cell;
                let flat = |text: &str| escape(&text.replace(['\r', '\n'], " "), in_table, false);
                pieces.push(Piece::Atom(format!(
                    "<ruby>{}<rt>{}</rt></ruby>",
                    flat(base),
                    flat(reading)
                )));
            }
            Inline::Anchor(name) => pieces.push(Piece::Atom(anchor_atom(name))),
            Inline::PageNumber => push_text(SLOT_TEXT, TextStyle::default(), pieces),
            Inline::NoteRef(index) => {
                pieces.push(Piece::Atom(format!("[^{}]", index.saturating_add(1))));
            }
            Inline::Math { latex, display } => {
                let atom = if *display && context.mode == Mode::Block && !context.in_link {
                    display_atom(latex, context.indent)
                } else {
                    math_atom(latex, context.mode == Mode::Cell)
                };
                if matches!(pieces.last(), Some(Piece::Math(_))) {
                    push_text(" ", TextStyle::default(), pieces);
                }
                pieces.push(Piece::Math(atom));
            }
            Inline::Image { alt, target } => {
                pieces.push(Piece::Atom(image_atom(alt, target.as_deref(), context)));
            }
            Inline::Link { target, inlines } => {
                if context.in_link {
                    flatten(inlines, context, pieces);
                } else if let Some(atom) = link_atom(target, inlines, context) {
                    pieces.push(Piece::Atom(atom));
                }
            }
        }
    }
}

fn push_text<'t>(text: &'t str, style: TextStyle, pieces: &mut Vec<Piece<'t>>) {
    let style = if style.code {
        TextStyle {
            code: true,
            ..TextStyle::default()
        }
    } else {
        style
    };
    let mut rest = text;
    while let Some(at) = rest.find(['\r', '\n']) {
        push_segment(rest.get(..at).unwrap_or_default(), style, pieces);
        pieces.push(Piece::Break);
        let after = rest.get(at..).unwrap_or_default();
        let ending = if after.starts_with("\r\n") { 2 } else { 1 };
        rest = after.get(ending..).unwrap_or_default();
    }
    push_segment(rest, style, pieces);
}

fn push_segment<'t>(segment: &'t str, style: TextStyle, pieces: &mut Vec<Piece<'t>>) {
    if segment.is_empty() {
        return;
    }
    if let Some(Piece::Text {
        text,
        style: previous,
    }) = pieces.last_mut()
        && *previous == style
    {
        text.to_mut().push_str(segment);
        return;
    }
    pieces.push(Piece::Text {
        text: Cow::Borrowed(segment),
        style,
    });
}

fn is_blank(piece: &Piece) -> bool {
    match piece {
        Piece::Break => true,
        Piece::Text { text, .. } => text.trim().is_empty(),
        Piece::Atom(_) | Piece::Math(_) => false,
    }
}

fn trim_edges(pieces: &mut Vec<Piece<'_>>) {
    while pieces.last().is_some_and(is_blank) {
        pieces.pop();
    }
    let leading = pieces.iter().take_while(|piece| is_blank(piece)).count();
    pieces.drain(..leading);
    if let Some(Piece::Text { text, .. }) = pieces.first_mut() {
        trim_cow(text, str::trim_start);
    }
    if let Some(Piece::Text { text, .. }) = pieces.last_mut() {
        trim_cow(text, str::trim_end);
    }
}

fn trim_cow(text: &mut Cow<'_, str>, trim: fn(&str) -> &str) {
    match text {
        Cow::Borrowed(borrowed) => *borrowed = trim(borrowed),
        Cow::Owned(owned) => {
            let kept = trim(owned);
            if kept.len() != owned.len() {
                *owned = kept.to_string();
            }
        }
    }
}

fn mark_runs(pieces: &[Piece<'_>]) -> Vec<[u32; MARK_COUNT]> {
    let mut runs = vec![[0; MARK_COUNT]; pieces.len()];
    let mut carry = [0u32; MARK_COUNT];
    for (piece, run) in pieces.iter().zip(runs.iter_mut()).rev() {
        match piece {
            Piece::Text { text, style } if text.trim().is_empty() => {
                for (count, marked) in carry.iter_mut().zip(marks_of(*style)) {
                    if !marked {
                        *count = 0;
                    }
                }
            }
            Piece::Text { style, .. } if !style.code => {
                for (count, marked) in carry.iter_mut().zip(marks_of(*style)) {
                    *count = if marked { count.saturating_add(1) } else { 0 };
                }
            }
            Piece::Text { .. } | Piece::Break | Piece::Atom(_) | Piece::Math(_) => {
                carry = [0; MARK_COUNT];
            }
        }
        *run = carry;
    }
    runs
}

fn render_pieces(pieces: &[Piece<'_>], context: Context, line_start: bool) -> String {
    let in_table = context.mode == Mode::Cell;
    let runs = mark_runs(pieces);
    let mut emphasis = Emphasis::default();
    let mut out = String::new();
    let mut content_end = 0;
    let mut at_line_start = line_start;
    let mut skip_space = false;
    for (piece, run) in pieces.iter().zip(&runs) {
        match piece {
            Piece::Text { text, style } => {
                let text = if at_line_start || skip_space {
                    text.trim_start()
                } else {
                    text.as_ref()
                };
                if text.is_empty() {
                    continue;
                }
                skip_space = false;
                let core = text.trim();
                if core.is_empty() {
                    emphasis.apply(run, content_end, None);
                    out.push_str(text);
                    continue;
                }
                let lead_length = text.len().saturating_sub(text.trim_start().len());
                let trail_start = lead_length.saturating_add(core.len());
                out.push_str(text.get(..lead_length).unwrap_or_default());
                if style.code {
                    emphasis.close_all(content_end);
                    out.push_str(&code_span(core, in_table));
                } else {
                    emphasis.apply(run, content_end, Some(out.len()));
                    let escape_start = at_line_start && !emphasis.is_open() && !in_table;
                    escape_into(&mut out, core, context, escape_start);
                }
                content_end = out.len();
                out.push_str(text.get(trail_start..).unwrap_or_default());
                at_line_start = false;
            }
            Piece::Break => {
                emphasis.close_all(content_end);
                if !at_line_start {
                    out.truncate(out.trim_end().len());
                }
                match context.mode {
                    Mode::Block => {
                        out.push_str(hard_break(&out));
                        out.push_str(&" ".repeat(context.indent));
                        at_line_start = true;
                    }
                    Mode::Heading => {
                        out.push(' ');
                        skip_space = true;
                    }
                    Mode::Cell => {
                        out.push_str("<br>");
                        skip_space = true;
                    }
                }
            }
            Piece::Atom(atom) | Piece::Math(atom) => {
                emphasis.close_all(content_end);
                if atom.starts_with('[') && !emphasis.has_event_at(out.len()) {
                    escape_before_bracket(&mut out);
                }
                out.push_str(atom);
                content_end = out.len();
                at_line_start = false;
                skip_space = false;
            }
        }
    }
    emphasis.close_all(content_end);
    emphasis.finish(&out)
}

fn link_atom(target: &str, inlines: &[Inline], context: Context) -> Option<String> {
    let context = Context {
        in_link: true,
        ..context
    };
    let mut pieces = Vec::new();
    flatten(inlines, context, &mut pieces);
    trim_edges(&mut pieces);
    let mut label = render_pieces(&pieces, context, false);
    if label.is_empty() {
        if target.is_empty() {
            return None;
        }
        let flat = target.replace(['\r', '\n'], " ");
        label = escape(&flat, context.mode == Mode::Cell, false);
    }
    Some(format!(
        "[{label}]({})",
        destination(target, context.mode == Mode::Cell)
    ))
}

fn math_atom(latex: &str, in_table: bool) -> String {
    if in_table {
        format!("${}$", latex.replace('|', "\\|"))
    } else {
        format!("${latex}$")
    }
}

fn display_atom(latex: &str, indent: usize) -> String {
    let pad = " ".repeat(indent);
    format!("$$\n{pad}{latex}\n{pad}$$")
}

fn anchor_atom(name: &str) -> String {
    let mut escaped = String::with_capacity(name.len());
    for character in name.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '"' => escaped.push_str("&quot;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '\r' | '\n' => escaped.push(' '),
            other => escaped.push(other),
        }
    }
    format!("<a id=\"{escaped}\"></a>")
}

fn image_atom(alt: &str, target: Option<&str>, context: Context) -> String {
    let in_table = context.mode == Mode::Cell;
    let flat = alt.replace(['\r', '\n'], " ");
    let alt = escape(&flat, in_table, false);
    match target {
        Some(url) => format!("![{alt}]({})", destination(url, in_table)),
        None => format!("![{alt}]()"),
    }
}

fn destination(target: &str, in_table: bool) -> String {
    let wrap = target.contains([' ', '(', ')', '<', '>']);
    let mut out = String::new();
    for (index, character) in target.char_indices() {
        let rest = target
            .get(index.saturating_add(character.len_utf8())..)
            .unwrap_or_default();
        match character {
            '&' if starts_entity(rest) => out.push_str("&amp;"),
            '<' if wrap => out.push_str("%3C"),
            '>' if wrap => out.push_str("%3E"),
            '\\' => out.push_str("%5C"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            '\t' => out.push_str("%09"),
            '|' if in_table => out.push_str("\\|"),
            other => out.push(other),
        }
    }
    if wrap { format!("<{out}>") } else { out }
}

fn escape(text: &str, in_table: bool, line_start: bool) -> String {
    let mut out = String::with_capacity(text.len());
    escape_plain(&mut out, text, in_table, line_start, None);
    out
}

fn escape_into(out: &mut String, text: &str, context: Context, line_start: bool) {
    let in_table = context.mode == Mode::Cell;
    if context.in_link {
        escape_plain(out, text, in_table, line_start, None);
        return;
    }
    let mut escaped = String::with_capacity(text.len());
    let mut escapes = Vec::new();
    escape_plain(&mut escaped, text, in_table, line_start, Some(&mut escapes));
    let sources: Vec<usize> = escapes
        .iter()
        .enumerate()
        .map(|(count, escape)| escape.saturating_sub(count))
        .collect();
    let to_text = |at: usize| at.saturating_sub(escapes.partition_point(|escape| *escape < at));
    let to_escaped = |at: usize| at.saturating_add(sources.partition_point(|source| *source < at));
    let mut copied = 0;
    for link in github_links(&escaped) {
        let start = to_text(link.start);
        let end = to_text(link.end);
        let label_end = to_escaped(end);
        let linked = escaped.get(link.start..link.end).unwrap_or_default();
        if !linked.contains('\\') {
            continue;
        }
        let label = escaped.get(link.start..label_end).unwrap_or_default();
        out.push_str(escaped.get(copied..link.start).unwrap_or_default());
        escape_before_bracket(out);
        let address = text.get(start..end).unwrap_or_default();
        let target = if link.needs_scheme {
            format!("http://{address}")
        } else {
            address.to_string()
        };
        out.push('[');
        out.push_str(label);
        out.push_str("](");
        out.push_str(&destination(&target, in_table));
        out.push(')');
        copied = label_end;
    }
    out.push_str(escaped.get(copied..).unwrap_or_default());
}

fn hard_break(before: &str) -> &'static str {
    let last_word = before
        .rfind(|c: char| c.is_whitespace() || c == '<')
        .map_or(before, |at| before.get(at..).unwrap_or_default());
    if github_links(last_word).is_empty() {
        "\\\n"
    } else {
        "  \n"
    }
}

fn escape_before_bracket(out: &mut String) {
    if let Some(kept) = out.strip_suffix(['!', '^']).map(str::len)
        && let Some(mark) = out.get(kept..).and_then(|tail| tail.chars().next())
    {
        out.truncate(kept);
        out.push('\\');
        out.push(mark);
    }
}

fn escape_plain(
    out: &mut String,
    text: &str,
    in_table: bool,
    line_start: bool,
    mut escapes: Option<&mut Vec<usize>>,
) {
    crate::work::add(text.len());
    out.reserve(text.len());
    let leading_digits = text
        .chars()
        .take_while(|c| is_digit(*c))
        .map(char::len_utf8)
        .sum::<usize>();
    for (index, character) in text.char_indices() {
        let rest = text
            .get(index.saturating_add(character.len_utf8())..)
            .unwrap_or_default();
        let needs_escape = match character {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '~' | '$' => true,
            '|' => in_table,
            '!' => rest.starts_with('['),
            '&' => starts_entity(rest),
            '#' | '+' | '-' | '=' => line_start && index == 0,
            '.' | ')' => {
                line_start
                    && leading_digits > 0
                    && index == leading_digits
                    && rest.chars().next().is_none_or(char::is_whitespace)
            }
            _ => false,
        };
        if needs_escape {
            if let Some(escapes) = escapes.as_deref_mut() {
                escapes.push(out.len());
            }
            out.push('\\');
        }
        out.push(character);
    }
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == SLOT
}

fn is_digit(character: char) -> bool {
    character.is_ascii_digit() || character == SLOT
}

fn starts_entity(rest: &str) -> bool {
    let body = match rest.strip_prefix('#') {
        Some(numeric) => numeric.strip_prefix(['x', 'X']).unwrap_or(numeric),
        None => {
            if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
                return false;
            }
            rest
        }
    };
    let name_length = body
        .find(|c: char| !c.is_ascii_alphanumeric() && c != SLOT)
        .unwrap_or(body.len());
    name_length > 0
        && body
            .get(name_length..)
            .is_some_and(|tail| tail.starts_with(';'))
}

#[cfg(test)]
#[path = "markdown.test.rs"]
mod tests;

use std::mem;

use crate::budget::Budget;
use crate::covering::Covering;
use crate::error::Error;
use crate::model::Block;
use crate::model::Document;
use crate::model::Marker;
use crate::model::Paragraph;
use crate::model::Role;

use self::inline::escape;
use self::inline::inline_text;
use self::notes::render_definitions;
use self::pages::render_pages;
use self::table::render_table;

mod bare_url;
mod cell_list;
mod emphasis;
mod inline;
mod notes;
mod pages;
mod table;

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

pub(crate) fn render(document: &Document, budget: &mut Budget) -> Result<String, Error> {
    let mut result = render_pages(document, budget);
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

#[cfg(test)]
#[path = "markdown.test.rs"]
mod tests;

use crate::budget::Budget;
use crate::model::Document;
use crate::model::Note;

use super::Blocks;
use super::Kind;
use super::Layout;
use super::render_block;

const NOTE_INDENT: &str = "    ";

pub(super) fn render_definitions(document: &Document, budget: &mut Budget) -> String {
    let mut out = String::new();
    let mut previous_spanned_blocks = None;
    let notes = document
        .notes
        .iter()
        .enumerate()
        .map(|(index, note)| (format!("[^{}]:", index.saturating_add(1)), note));
    let comments = document
        .comments
        .iter()
        .enumerate()
        .map(|(index, note)| (format!("[^c{}]:", index.saturating_add(1)), note));
    for (label, note) in notes.chain(comments) {
        if !budget.alive() {
            break;
        }
        let (text, spanned_blocks) = render_note(&label, note, budget);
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

fn render_note(label: &str, note: &Note, budget: &mut Budget) -> (String, bool) {
    let mut lists = Layout::default();
    let rendered = note
        .blocks
        .iter()
        .filter_map(|block| render_block(block, &mut lists, budget))
        .collect();
    definition(label, rendered)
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
    let rest = rest.take();
    let text = match (first, rest.is_empty()) {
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

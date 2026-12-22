use std::borrow::Cow;

use crate::model::Inline;
use crate::model::TextStyle;

use super::Context;
use super::Mode;
use super::bare_url::BareUrl;
use super::bare_url::github_links;
use super::emphasis::Emphasis;
use super::emphasis::MARK_COUNT;
use super::emphasis::marks_of;

pub(super) const SLOT: char = '\u{FDD0}';
const SLOT_TEXT: &str = "\u{FDD0}";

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

pub(super) fn inline_text(inlines: &[Inline], context: Context, line_start: bool) -> String {
    let mut pieces = Vec::new();
    flatten(inlines, context, &mut pieces);
    trim_edges(&mut pieces);
    bridge_spaces(&mut pieces);
    render_pieces(&pieces, context, line_start)
}

fn bridge_spaces(pieces: &mut [Piece<'_>]) {
    for at in 1..pieces.len().saturating_sub(1) {
        let (Some(Piece::Text { style: before, .. }), Some(Piece::Text { style: after, .. })) =
            (pieces.get(at - 1), pieces.get(at + 1))
        else {
            continue;
        };
        let (bold, italic) = (
            before.bold && after.bold && !before.code && !after.code,
            before.italic && after.italic && !before.code && !after.code,
        );
        if let Some(Piece::Text { text, style }) = pieces.get_mut(at)
            && !style.code
            && !text.is_empty()
            && text.chars().all(char::is_whitespace)
        {
            style.bold |= bold;
            style.italic |= italic;
        }
    }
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
            Inline::CommentRef(index) => {
                pieces.push(Piece::Atom(format!("[^c{}]", index.saturating_add(1))));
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
    while let Some(at) = rest.bytes().position(|byte| matches!(byte, b'\r' | b'\n')) {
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

fn mark_runs(pieces: &[Piece<'_>], joins_breaks: bool) -> Vec<[u32; MARK_COUNT]> {
    let mut runs = vec![[0; MARK_COUNT]; pieces.len()];
    let mut carry = [0u32; MARK_COUNT];
    for (at, (piece, run)) in pieces.iter().zip(runs.iter_mut()).enumerate().rev() {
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
            Piece::Break if joins_breaks => {
                let before = at.checked_sub(1).and_then(|left| pieces.get(left));
                let marks = match before {
                    Some(Piece::Text { style, .. }) if !style.code => marks_of(*style),
                    _ => [false; MARK_COUNT],
                };
                for (count, marked) in carry.iter_mut().zip(marks) {
                    if !marked {
                        *count = 0;
                    }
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
    let runs = mark_runs(pieces, context.mode != Mode::Block);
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
                if context.mode == Mode::Block {
                    emphasis.close_all(content_end);
                } else {
                    emphasis.apply(run, content_end, None);
                }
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
    emphasis.finish(out)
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

pub(super) fn escape(text: &str, in_table: bool, line_start: bool) -> String {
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
    let start = out.len();
    let mut escapes = Vec::new();
    escape_plain(out, text, in_table, line_start, Some(&mut escapes));
    let links = github_links(out.get(start..).unwrap_or_default());
    let escaped_in = |link: &BareUrl| {
        let from = start.saturating_add(link.start);
        let linked = out.get(from..start.saturating_add(link.end));
        linked.is_some_and(|linked| linked.contains('\\'))
    };
    if !links.iter().any(escaped_in) {
        return;
    }
    let escaped = out.split_off(start);
    for escape in &mut escapes {
        *escape = escape.saturating_sub(start);
    }
    let sources: Vec<usize> = escapes
        .iter()
        .enumerate()
        .map(|(count, escape)| escape.saturating_sub(count))
        .collect();
    let to_text = |at: usize| at.saturating_sub(escapes.partition_point(|escape| *escape < at));
    let to_escaped = |at: usize| at.saturating_add(sources.partition_point(|source| *source < at));
    let mut copied = 0;
    for link in links {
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
    let bytes = text.as_bytes();
    let mut copied = 0;
    for (index, byte) in bytes.iter().enumerate() {
        let after = index.saturating_add(1);
        let needs_escape = match byte {
            b'\\' | b'`' | b'*' | b'_' | b'[' | b']' | b'<' | b'>' | b'~' | b'$' => true,
            b'|' => in_table,
            b'!' => bytes.get(after) == Some(&b'['),
            b'&' => starts_entity(text.get(after..).unwrap_or_default()),
            b'#' | b'+' | b'-' | b'=' => line_start && index == 0,
            b'.' | b')' => {
                line_start
                    && leading_digits > 0
                    && index == leading_digits
                    && text
                        .get(after..)
                        .and_then(|rest| rest.chars().next())
                        .is_none_or(char::is_whitespace)
            }
            _ => false,
        };
        if needs_escape {
            out.push_str(text.get(copied..index).unwrap_or_default());
            copied = index;
            if let Some(escapes) = escapes.as_deref_mut() {
                escapes.push(out.len());
            }
            out.push('\\');
        }
    }
    out.push_str(text.get(copied..).unwrap_or_default());
}

pub(super) fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == SLOT
}

fn is_digit(character: char) -> bool {
    character.is_ascii_digit() || character == SLOT
}

pub(super) fn in_entity_name(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == SLOT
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
        .find(|c: char| !in_entity_name(c))
        .unwrap_or(body.len());
    name_length > 0
        && body
            .get(name_length..)
            .is_some_and(|tail| tail.starts_with(';'))
}

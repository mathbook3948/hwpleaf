use crate::work;

use super::words::LONGEST_KEYWORD;
use super::words::keyword_prefix;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind<'s> {
    Word(&'s str),
    Num(&'s str),
    Sym(&'s str),
    Quote(&'s str),
    OpenBrace,
    CloseBrace,
    Caret,
    Underscore,
    Tilde,
    Tick,
    Prime,
    Hash,
    Amp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Token<'s> {
    pub(super) kind: Kind<'s>,
    pub(super) space_before: bool,
}

const COMPOUND_SYMBOLS: [&str; 16] = [
    "<->", "<=>", "<<<", ">>>", "+-", "-+", "<=", ">=", "!=", "==", "->", "<-", "=>", "<<", ">>",
    "||",
];

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || (!c.is_ascii() && c.is_alphabetic())
}

pub(super) fn is_blank(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(
            u32::from(c),
            0x0300..=0x036F
                | 0x1AB0..=0x1AFF
                | 0x1DC0..=0x1DFF
                | 0x200B..=0x200F
                | 0x202A..=0x202E
                | 0x2060..=0x206F
                | 0x20D0..=0x20FF
                | 0xFE00..=0xFE0F
                | 0xFE20..=0xFE2F
                | 0xFEFF
                | 0xE0000..=0xE0FFF
        )
}

fn punctuation(c: char) -> Option<Kind<'static>> {
    match c {
        '{' => Some(Kind::OpenBrace),
        '}' => Some(Kind::CloseBrace),
        '^' => Some(Kind::Caret),
        '_' => Some(Kind::Underscore),
        '~' => Some(Kind::Tilde),
        '`' => Some(Kind::Tick),
        '\'' => Some(Kind::Prime),
        '#' => Some(Kind::Hash),
        '&' => Some(Kind::Amp),
        _ => None,
    }
}

fn private_symbol(c: char) -> Option<&'static str> {
    match c {
        '\u{E04D}' => Some("|"),
        _ => None,
    }
}

fn run_end(src: &str, start: usize, accepts: impl Fn(char) -> bool) -> usize {
    let mut end = start;
    for c in src[start..].chars() {
        if !accepts(c) {
            break;
        }
        work::add(1);
        end += c.len_utf8();
    }
    end
}

fn head_end(src: &str, start: usize) -> usize {
    let mut end = start;
    for c in src[start..].chars().take(LONGEST_KEYWORD + 1) {
        if !is_letter(c) {
            break;
        }
        work::add(1);
        end += c.len_utf8();
    }
    end
}

fn number_end(src: &str, start: usize) -> usize {
    let mut end = run_end(src, start, |c| c.is_ascii_digit());
    loop {
        let rest = &src[end..];
        let mut chars = rest.chars();
        let fraction =
            chars.next() == Some('.') && chars.next().is_some_and(|c| c.is_ascii_digit());
        if !fraction {
            return end;
        }
        end = run_end(src, end + 1, |c| c.is_ascii_digit());
    }
}

pub(super) fn tokenize(src: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut space_before = true;
    let mut at = 0;
    while let Some(c) = src[at..].chars().next() {
        work::add(1);
        if is_blank(c) {
            space_before = true;
            at += c.len_utf8();
            continue;
        }
        let (kind, end) = if let Some(kind) = punctuation(c) {
            (kind, at + 1)
        } else if c == '"' {
            let body = at + 1;
            let close = src[body..].find('"').map_or(src.len(), |i| body + i);
            work::add(1);
            (Kind::Quote(&src[body..close]), (close + 1).min(src.len()))
        } else if c.is_ascii_digit() {
            let end = number_end(src, at);
            (Kind::Num(&src[at..end]), end)
        } else if is_letter(c) {
            let head = head_end(src, at);
            let end = match keyword_prefix(&src[at..head]) {
                Some(prefix) => at + prefix,
                None => run_end(src, head, is_letter),
            };
            (Kind::Word(&src[at..end]), end)
        } else if let Some(compound) = COMPOUND_SYMBOLS
            .iter()
            .find(|compound| src[at..].starts_with(**compound))
        {
            (Kind::Sym(compound), at + compound.len())
        } else if let Some(symbol) = private_symbol(c) {
            (Kind::Sym(symbol), at + c.len_utf8())
        } else {
            let end = at + c.len_utf8();
            (Kind::Sym(&src[at..end]), end)
        };
        tokens.push(Token { kind, space_before });
        space_before = false;
        at = end;
    }
    tokens
}

#[cfg(test)]
#[path = "lexer.test.rs"]
mod tests;

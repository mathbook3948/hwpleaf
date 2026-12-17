use crate::budget::Budget;
use crate::model::Inline;
use crate::source;

const PREFIXES: [&str; 5] = [
    "\u{CC28}\u{B840} \u{AC1C}\u{C694}",
    "\u{CC28}\u{B840}",
    "\u{BAA9}\u{CC28}",
    "toc",
    "contents",
];
const MAX_LEVEL: u8 = 9;

pub(super) fn levels(document: &source::Document, budget: &mut Budget) -> Vec<Option<u8>> {
    let count = document.styles.len();
    if !budget.bytes(count.saturating_mul(size_of::<Option<u8>>())) {
        return Vec::new();
    }
    document
        .styles
        .iter()
        .map(|style| {
            crate::work::add(style.name.len().saturating_add(style.english_name.len()));
            level(&style.name).or_else(|| level(&style.english_name))
        })
        .collect()
}

fn level(name: &str) -> Option<u8> {
    let lower = name.trim().to_lowercase();
    let rest = PREFIXES
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix))?;
    let mut digits = rest.trim_start().chars();
    let digit = digits.next().and_then(|c| c.to_digit(10))?;
    if digits.next().is_some() {
        return None;
    }
    let level = u8::try_from(digit).ok()?;
    (1..=MAX_LEVEL).contains(&level).then_some(level)
}

pub(super) fn drop_page_number(inlines: &mut Vec<Inline>) {
    let Some((index, inner, offset)) = last_tab(inlines) else {
        return;
    };
    let mut tail = String::new();
    if !gather(inlines, index, inner, offset, &mut tail) || !is_page_number(tail.trim()) {
        return;
    }
    let removed_link = inlines
        .iter()
        .skip(index.saturating_add(1))
        .find_map(|inline| {
            if let Inline::Link { target, .. } = inline {
                Some(target.clone())
            } else {
                None
            }
        });
    let kept_anchors: Vec<Inline> = inlines
        .drain(index.saturating_add(1)..)
        .filter(|inline| matches!(inline, Inline::Anchor(_)))
        .collect();
    cut(inlines, index, inner, offset);
    inlines.extend(kept_anchors);
    if let Some(target) = removed_link
        && !inlines
            .iter()
            .any(|inline| matches!(inline, Inline::Link { .. }))
        && inlines
            .iter()
            .any(|inline| !matches!(inline, Inline::Anchor(_)))
    {
        let titled = std::mem::take(inlines);
        let (anchors, title): (Vec<Inline>, Vec<Inline>) = titled
            .into_iter()
            .partition(|inline| matches!(inline, Inline::Anchor(_)));
        inlines.extend(anchors);
        inlines.push(Inline::Link {
            target,
            inlines: title,
        });
    }
}

fn last_tab(inlines: &[Inline]) -> Option<(usize, Option<usize>, usize)> {
    for (index, inline) in inlines.iter().enumerate().rev() {
        match inline {
            Inline::Text { text, .. } => {
                if let Some(offset) = text.rfind('\t') {
                    return Some((index, None, offset));
                }
            }
            Inline::Link { inlines: inner, .. } => {
                for (at, leaf) in inner.iter().enumerate().rev() {
                    if let Inline::Text { text, .. } = leaf
                        && let Some(offset) = text.rfind('\t')
                    {
                        return Some((index, Some(at), offset));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn gather(
    inlines: &[Inline],
    index: usize,
    inner: Option<usize>,
    offset: usize,
    tail: &mut String,
) -> bool {
    for (at, inline) in inlines.iter().enumerate().skip(index) {
        match inline {
            Inline::Text { text, .. } => {
                let from = if at == index {
                    offset.saturating_add(1)
                } else {
                    0
                };
                tail.push_str(text.get(from..).unwrap_or_default());
            }
            Inline::Link {
                inlines: leaves, ..
            } => {
                let first = if at == index { inner.unwrap_or(0) } else { 0 };
                for (position, leaf) in leaves.iter().enumerate().skip(first) {
                    let Inline::Text { text, .. } = leaf else {
                        return false;
                    };
                    let from = if at == index && Some(position) == inner {
                        offset.saturating_add(1)
                    } else {
                        0
                    };
                    tail.push_str(text.get(from..).unwrap_or_default());
                }
            }
            Inline::Anchor(_) => {}
            _ => return false,
        }
    }
    true
}

fn cut(inlines: &mut Vec<Inline>, index: usize, inner: Option<usize>, offset: usize) {
    let Some(inline) = inlines.get_mut(index) else {
        return;
    };
    match (inline, inner) {
        (Inline::Text { text, .. }, None) => {
            text.truncate(offset);
            let kept = text.trim_end().len();
            text.truncate(kept);
            if text.is_empty() {
                inlines.remove(index);
            }
        }
        (
            Inline::Link {
                inlines: leaves, ..
            },
            Some(at),
        ) => {
            leaves.truncate(at.saturating_add(1));
            if let Some(Inline::Text { text, .. }) = leaves.get_mut(at) {
                text.truncate(offset);
                let kept = text.trim_end().len();
                text.truncate(kept);
                if text.is_empty() {
                    leaves.remove(at);
                }
            }
            if leaves.is_empty() {
                inlines.remove(index);
            }
        }
        _ => {}
    }
}

fn is_page_number(text: &str) -> bool {
    let roman = |c: char| matches!(c, 'i' | 'v' | 'x' | 'l');
    !text.is_empty()
        && (text.chars().all(|c| c.is_ascii_digit())
            || text.chars().all(roman)
            || text
                .chars()
                .all(|c| roman(c.to_ascii_lowercase()) && c.is_ascii_uppercase()))
}

#[cfg(test)]
#[path = "toc.test.rs"]
mod tests;

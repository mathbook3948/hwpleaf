#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BareUrl {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) needs_scheme: bool,
}

const SCHEMES: [&str; 3] = ["http://", "https://", "ftp://"];
const WEB: &str = "www.";

#[derive(Clone, Copy, Debug, Default)]
struct Host {
    start: usize,
    end: usize,
    last_dot: Option<usize>,
    dot_before: Option<usize>,
    last_underscore: Option<usize>,
    underscore_before_last_dot: Option<usize>,
}

impl Host {
    fn scan(markdown: &str, start: usize) -> Self {
        let mut host = Host {
            start,
            end: start,
            ..Host::default()
        };
        for (offset, character) in markdown.get(start..).unwrap_or_default().char_indices() {
            if !is_host_character(character) {
                break;
            }
            let at = start.saturating_add(offset);
            match character {
                '.' => {
                    host.dot_before = host.last_dot;
                    host.last_dot = Some(at);
                    host.underscore_before_last_dot = host.last_underscore;
                }
                '_' => host.last_underscore = Some(at),
                _ => {}
            }
            host.end = at.saturating_add(character.len_utf8());
        }
        crate::work::add(host.end.saturating_sub(start));
        host
    }

    fn accepts(&self, start: usize) -> bool {
        let after = |position: Option<usize>, floor: usize| position.filter(|at| *at > floor);
        let last_dot = after(self.last_dot, start);
        let underscore_in_last = after(self.last_underscore, last_dot.unwrap_or(start)).is_some();
        let underscore_in_previous = last_dot.is_some_and(|dot| {
            let floor = after(self.dot_before, start).unwrap_or(start);
            after(self.underscore_before_last_dot, floor).is_some_and(|at| at < dot)
        });
        !underscore_in_last && !underscore_in_previous
    }
}

pub(super) fn github_links(markdown: &str) -> Vec<BareUrl> {
    let bytes = markdown.as_bytes();
    let mut found = Vec::new();
    let mut host = Host::default();
    let mut stop = 0;
    let mut index = 0;
    while index < bytes.len() {
        let rest = bytes.get(index..).unwrap_or_default();
        let skipped = rest
            .iter()
            .position(|byte| matches!(byte, b'h' | b'H' | b'f' | b'F' | b'w'))
            .unwrap_or(rest.len());
        crate::work::add(skipped);
        index = index.saturating_add(skipped);
        if index >= bytes.len() {
            break;
        }
        crate::work::add(1);
        let Some((host_start, needs_scheme)) = link_start(bytes, index) else {
            index = index.saturating_add(1);
            continue;
        };
        if host_start >= host.end || host_start < host.start {
            host = Host::scan(markdown, host_start);
        }
        let first = markdown
            .get(host_start..)
            .and_then(|tail| tail.chars().next());
        if !first.is_some_and(super::inline::is_word) || !host.accepts(host_start) {
            index = index.saturating_add(1);
            continue;
        }
        if stop <= index {
            stop = markdown
                .get(index..)
                .and_then(|tail| tail.find(|c: char| c.is_whitespace() || c == '<'))
                .map_or(markdown.len(), |at| index.saturating_add(at));
            crate::work::add(stop.saturating_sub(index));
        }
        let end = trim_trailing(markdown, host_start, stop);
        found.push(BareUrl {
            start: index,
            end,
            needs_scheme,
        });
        index = end.max(index.saturating_add(1));
    }
    found
}

fn link_start(bytes: &[u8], index: usize) -> Option<(usize, bool)> {
    let before = index.checked_sub(1).and_then(|at| bytes.get(at)).copied();
    let rest = bytes.get(index..).unwrap_or_default();
    if !before.is_some_and(|byte| byte.is_ascii_alphabetic())
        && let Some(scheme) = SCHEMES
            .iter()
            .find(|scheme| starts_with_ignoring_case(rest, scheme))
    {
        return Some((index.saturating_add(scheme.len()), false));
    }
    let web_may_start = before
        .is_none_or(|byte| byte.is_ascii_whitespace() || matches!(byte, b'*' | b'_' | b'~' | b'('));
    (web_may_start && rest.starts_with(WEB.as_bytes())).then_some((index, true))
}

fn is_host_character(character: char) -> bool {
    super::inline::is_word(character) || matches!(character, '-' | '_' | '.' | '\\')
}

fn starts_with_ignoring_case(bytes: &[u8], prefix: &str) -> bool {
    bytes
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn trim_trailing(text: &str, start: usize, mut end: usize) -> usize {
    let url = text.get(start..end).unwrap_or_default();
    crate::work::add(url.len());
    let opening = url.matches('(').count();
    let mut closing = url.matches(')').count();
    while end > start {
        let url = text.get(start..end).unwrap_or_default();
        let Some(last) = url.chars().next_back() else {
            break;
        };
        let shorter = end.saturating_sub(last.len_utf8());
        end = match last {
            '?' | '!' | '.' | ',' | ':' | '*' | '_' | '~' | '\'' | '"' => shorter,
            ')' if closing > opening => {
                closing = closing.saturating_sub(1);
                shorter
            }
            ';' => match entity_start(url) {
                Some(at) => start.saturating_add(at),
                None => break,
            },
            _ => break,
        };
    }
    end
}

fn entity_start(url: &str) -> Option<usize> {
    let body = url.strip_suffix(';')?;
    let name_start = body
        .rfind(|c: char| !super::inline::in_entity_name(c))
        .map_or(0, |at| at.saturating_add(1));
    let ampersand = name_start.checked_sub(1)?;
    (name_start < body.len() && body.get(ampersand..name_start) == Some("&")).then_some(ampersand)
}

#[cfg(test)]
#[path = "bare_url.test.rs"]
mod tests;

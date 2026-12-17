use crate::model::TextStyle;
use crate::model::Vertical;

pub(super) const MARK_COUNT: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Strike,
    Bold,
    Italic,
    Underline,
    Superscript,
    Subscript,
    BoldItalic,
}

const MARKS: [Mark; MARK_COUNT] = [
    Mark::Strike,
    Mark::Bold,
    Mark::Italic,
    Mark::Underline,
    Mark::Superscript,
    Mark::Subscript,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Star,
    Tilde,
}

impl Mark {
    fn family(self) -> Option<Family> {
        match self {
            Mark::Bold | Mark::Italic | Mark::BoldItalic => Some(Family::Star),
            Mark::Strike => Some(Family::Tilde),
            Mark::Underline | Mark::Superscript | Mark::Subscript => None,
        }
    }

    fn covers(self, mark: Mark) -> bool {
        self == mark || (self == Mark::BoldItalic && matches!(mark, Mark::Bold | Mark::Italic))
    }

    fn delimiter(self) -> &'static str {
        match self {
            Mark::Strike => "~~",
            Mark::Bold => "**",
            Mark::Italic => "*",
            Mark::BoldItalic => "***",
            Mark::Underline | Mark::Superscript | Mark::Subscript => "",
        }
    }

    fn tag(self, opens: bool) -> &'static str {
        match (self, opens) {
            (Mark::Strike, true) => "<del>",
            (Mark::Strike, false) => "</del>",
            (Mark::Bold, true) => "<strong>",
            (Mark::Bold, false) => "</strong>",
            (Mark::Italic, true) => "<em>",
            (Mark::Italic, false) => "</em>",
            (Mark::BoldItalic, true) => "<strong><em>",
            (Mark::BoldItalic, false) => "</em></strong>",
            (Mark::Underline, true) => "<u>",
            (Mark::Underline, false) => "</u>",
            (Mark::Superscript, true) => "<sup>",
            (Mark::Superscript, false) => "</sup>",
            (Mark::Subscript, true) => "<sub>",
            (Mark::Subscript, false) => "</sub>",
        }
    }
}

pub(super) fn marks_of(style: TextStyle) -> [bool; MARK_COUNT] {
    [
        style.strike,
        style.bold,
        style.italic,
        style.underline,
        style.vertical == Vertical::Superscript,
        style.vertical == Vertical::Subscript,
    ]
}

#[derive(Clone, Copy, Debug)]
struct Event {
    at: usize,
    mark: Mark,
    span: usize,
    opens: bool,
}

#[derive(Clone, Copy, Debug)]
struct Open {
    mark: Mark,
    span: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Edge,
    Tag,
    StrikeBesideStar,
    Text(char),
}

#[derive(Debug, Default)]
pub(super) struct Emphasis {
    open: Vec<Open>,
    events: Vec<Event>,
    spans: usize,
}

impl Emphasis {
    pub(super) fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    pub(super) fn has_event_at(&self, at: usize) -> bool {
        self.events.last().is_some_and(|event| event.at == at)
    }

    pub(super) fn close_all(&mut self, at: usize) {
        while let Some(open) = self.open.pop() {
            self.push(at, open, false);
        }
    }

    pub(super) fn apply(
        &mut self,
        runs: &[u32; MARK_COUNT],
        close_at: usize,
        open_at: Option<usize>,
    ) {
        let wanted = |mark: Mark| {
            MARKS
                .iter()
                .zip(runs)
                .any(|(candidate, run)| *run > 0 && mark.covers(*candidate))
                && (mark != Mark::BoldItalic || runs.get(1) == runs.get(2))
        };
        let kept = self
            .open
            .iter()
            .take_while(|open| wanted(open.mark))
            .count();
        while self.open.len() > kept {
            if let Some(open) = self.open.pop() {
                self.push(close_at, open, false);
            }
        }
        let Some(open_at) = open_at else {
            return;
        };
        let mut opening: Vec<(Mark, u32)> = MARKS
            .iter()
            .zip(runs)
            .filter(|(mark, run)| {
                **run > 0 && !self.open.iter().any(|open| open.mark.covers(**mark))
            })
            .map(|(mark, run)| (*mark, *run))
            .collect();
        let bold = opening.iter().position(|(mark, _)| *mark == Mark::Bold);
        let italic = opening.iter().position(|(mark, _)| *mark == Mark::Italic);
        if let (Some(bold), Some(italic)) = (bold, italic)
            && opening.get(bold).map(|entry| entry.1) == opening.get(italic).map(|entry| entry.1)
            && let Some(entry) = opening.get_mut(bold)
        {
            entry.0 = Mark::BoldItalic;
            opening.remove(italic);
        }
        opening.sort_by_key(|(_, run)| std::cmp::Reverse(*run));
        for (mark, _) in opening {
            let span = self.spans;
            self.spans = self.spans.saturating_add(1);
            let open = Open { mark, span };
            self.push(open_at, open, true);
            self.open.push(open);
        }
    }

    fn push(&mut self, at: usize, open: Open, opens: bool) {
        self.events.push(Event {
            at,
            mark: open.mark,
            span: open.span,
            opens,
        });
    }

    pub(super) fn finish(self, text: &str) -> String {
        if self.events.is_empty() {
            return text.to_string();
        }
        let mut ends = vec![(0, 0); self.spans];
        for (index, event) in self.events.iter().enumerate() {
            if let Some(end) = ends.get_mut(event.span) {
                if event.opens {
                    end.0 = index;
                } else {
                    end.1 = index;
                }
            }
        }
        let events = self
            .events
            .into_iter()
            .map(|event| Event {
                at: event.at.min(text.len()),
                ..event
            })
            .collect();
        let mut paragraph = Written {
            text,
            events,
            ends,
            markdown: Vec::new(),
        };
        paragraph.keep_flanking_spans();
        paragraph.demote_touching_runs();
        paragraph.demote_openers_that_could_close();
        paragraph.write()
    }
}

#[derive(Debug)]
struct Written<'t> {
    text: &'t str,
    events: Vec<Event>,
    ends: Vec<(usize, usize)>,
    markdown: Vec<bool>,
}

impl Written<'_> {
    fn at(&self, index: usize) -> usize {
        self.events.get(index).map_or(0, |event| event.at)
    }

    fn is_markdown(&self, span: usize) -> bool {
        self.markdown.get(span).copied().unwrap_or(false)
    }

    fn demote(&mut self, span: usize) {
        if let Some(flag) = self.markdown.get_mut(span) {
            *flag = false;
        }
    }

    fn side(&self, index: usize, before: bool) -> Side {
        let position = self.at(index);
        let neighbour = if before {
            index.checked_sub(1)
        } else {
            index.checked_add(1)
        };
        if let Some(other) = neighbour.and_then(|other| self.events.get(other))
            && other.at == position
        {
            return self.touching(index, other);
        }
        let character = if before {
            self.text
                .get(..position)
                .and_then(|head| head.chars().next_back())
        } else {
            self.text
                .get(position..)
                .and_then(|tail| tail.chars().next())
        };
        character.map_or(Side::Edge, Side::Text)
    }

    fn touching(&self, index: usize, other: &Event) -> Side {
        let star = self.events.get(index).and_then(|event| event.mark.family());
        if star == Some(Family::Star) && other.mark == Mark::Strike {
            Side::StrikeBesideStar
        } else {
            Side::Tag
        }
    }

    fn keep_flanking_spans(&mut self) {
        self.markdown = self
            .ends
            .iter()
            .map(|(open, close)| {
                self.events
                    .get(*open)
                    .and_then(|event| event.mark.family())
                    .is_some()
                    && opens_emphasis(self.side(*open, true), self.side(*open, false))
                    && closes_emphasis(self.side(*close, true), self.side(*close, false))
            })
            .collect();
    }

    fn demote_touching_runs(&mut self) {
        let mut start = 0;
        while start < self.events.len() {
            let position = self.at(start);
            let end = (start..self.events.len())
                .find(|index| self.at(*index) != position)
                .unwrap_or(self.events.len());
            for family in [Family::Star, Family::Tilde] {
                let members: Vec<&Event> = self
                    .events
                    .get(start..end)
                    .unwrap_or_default()
                    .iter()
                    .filter(|event| {
                        event.mark.family() == Some(family) && self.is_markdown(event.span)
                    })
                    .collect();
                if is_nested_pair(&members) {
                    continue;
                }
                let mut spans: Vec<usize> = members.iter().map(|event| event.span).collect();
                spans.sort_by_key(|span| {
                    let (open, close) = self.ends.get(*span).copied().unwrap_or_default();
                    (
                        self.at(close).saturating_sub(self.at(open)),
                        std::cmp::Reverse(open),
                    )
                });
                for span in spans.into_iter().skip(1) {
                    self.demote(span);
                }
            }
            start = end;
        }
    }

    fn demote_openers_that_could_close(&mut self) {
        let mut enclosing: Vec<usize> = Vec::new();
        for index in 0..self.events.len() {
            let Some(event) = self.events.get(index).copied() else {
                continue;
            };
            if event.mark.family() != Some(Family::Star) || !self.is_markdown(event.span) {
                continue;
            }
            if !event.opens {
                if enclosing.last() == Some(&event.span) {
                    enclosing.pop();
                }
                continue;
            }
            let outer_opens_here = enclosing.last().is_some_and(|outer| {
                self.ends
                    .get(*outer)
                    .is_some_and(|(open, _)| self.at(*open) == event.at)
            });
            if !enclosing.is_empty()
                && !outer_opens_here
                && may_close(self.side(index, true), self.side(index, false))
            {
                self.demote(event.span);
                continue;
            }
            enclosing.push(event.span);
        }
    }

    fn write(&self) -> String {
        let mut out = String::with_capacity(
            self.text
                .len()
                .saturating_add(self.events.len().saturating_mul(8)),
        );
        let mut copied = 0;
        for event in &self.events {
            out.push_str(self.text.get(copied..event.at).unwrap_or_default());
            copied = event.at;
            if self.is_markdown(event.span) {
                out.push_str(event.mark.delimiter());
            } else {
                out.push_str(event.mark.tag(event.opens));
            }
        }
        out.push_str(self.text.get(copied..).unwrap_or_default());
        out
    }
}

fn is_nested_pair(members: &[&Event]) -> bool {
    match members {
        [first, second] => {
            first.opens == second.opens
                && matches!(
                    (first.mark, second.mark),
                    (Mark::Bold, Mark::Italic) | (Mark::Italic, Mark::Bold)
                )
        }
        _ => false,
    }
}

fn may_close(before: Side, after: Side) -> bool {
    let before_is_punctuation = match before {
        Side::Edge => return false,
        Side::Tag => true,
        Side::StrikeBesideStar => false,
        Side::Text(character) if is_space(character) => return false,
        Side::Text(character) => is_punctuation(character),
    };
    let after_breaks = match after {
        Side::Edge | Side::Tag | Side::StrikeBesideStar => true,
        Side::Text(character) => {
            character_may_be_space(character) || character_may_be_punctuation(character)
        }
    };
    !before_is_punctuation || after_breaks
}

fn opens_emphasis(outside: Side, inside: Side) -> bool {
    flanks(outside, inside)
}

fn closes_emphasis(inside: Side, outside: Side) -> bool {
    flanks(outside, inside)
}

fn flanks(outside: Side, inside: Side) -> bool {
    let inside_may_be_punctuation = match inside {
        Side::Edge => return false,
        Side::Tag | Side::StrikeBesideStar => true,
        Side::Text(character) if character_may_be_space(character) => return false,
        Side::Text(character) => character_may_be_punctuation(character),
    };
    let outside_breaks = match outside {
        Side::Edge | Side::Tag => true,
        Side::StrikeBesideStar => false,
        Side::Text(character) => is_space(character) || is_punctuation(character),
    };
    !inside_may_be_punctuation || outside_breaks
}

fn character_may_be_space(character: char) -> bool {
    character.is_whitespace()
}

fn character_may_be_punctuation(character: char) -> bool {
    !super::inline::is_word(character)
        || matches!(character, '\u{2460}'..='\u{24FF}' | '\u{1F130}'..='\u{1F189}')
}

fn is_space(character: char) -> bool {
    matches!(
        character,
        ' ' | '\t' | '\n' | '\u{0C}' | '\r' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

fn is_punctuation(character: char) -> bool {
    character.is_ascii_punctuation()
        || matches!(
            character,
            '\u{A1}'
                | '\u{A7}'
                | '\u{AB}'
                | '\u{B6}'
                | '\u{B7}'
                | '\u{BB}'
                | '\u{BF}'
                | '\u{2010}'..='\u{2027}'
                | '\u{2030}'..='\u{2043}'
                | '\u{3001}'..='\u{3003}'
                | '\u{3008}'..='\u{3011}'
                | '\u{3014}'..='\u{301F}'
                | '\u{FF01}'..='\u{FF03}'
                | '\u{FF05}'..='\u{FF0A}'
                | '\u{FF0C}'..='\u{FF0F}'
                | '\u{FF1A}'..='\u{FF1B}'
                | '\u{FF1F}'..='\u{FF20}'
                | '\u{FF3B}'..='\u{FF3D}'
                | '\u{FF3F}'
                | '\u{FF5B}'
                | '\u{FF5D}'
                | '\u{FF5F}'..='\u{FF65}'
        )
}

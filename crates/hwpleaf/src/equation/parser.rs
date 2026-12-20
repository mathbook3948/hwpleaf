use std::borrow::Cow;

use super::lexer::Kind;
use super::lexer::Token;
use super::tree::Item;
use super::tree::MAX_DEPTH;
use super::tree::Node;
use super::tree::Seq;
use super::tree::push_node;
use super::words::Cmd;
use super::words::DELIMITERS;
use super::words::EnvKind;
use super::words::Slot;
use super::words::Word;
use super::words::lookup;
use crate::work;

const PRIME: &str = "\\prime";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    End,
    Close,
    Right,
    Row,
    Col,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mode {
    right: bool,
    cells: bool,
}

impl Mode {
    const PLAIN: Self = Self {
        right: false,
        cells: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Glue,
    Script,
    Block,
    Stop,
}

struct Parser<'t, 's> {
    tokens: &'t [Token<'s>],
    pos: usize,
    skipped_open: usize,
    brace_brackets: Vec<bool>,
}

pub(super) fn parse(tokens: &[Token<'_>]) -> Seq {
    let mut parser = Parser {
        tokens,
        pos: 0,
        skipped_open: 0,
        brace_brackets: brace_brackets(tokens),
    };
    let mut items = Vec::new();
    loop {
        let (seq, stop) = parser.sequence(0, Mode::PLAIN);
        items.extend(seq.items);
        if stop == Stop::End {
            return Seq::from_items(items);
        }
        parser.pos += 1;
    }
}

fn sym_tex(text: &str) -> Cow<'static, str> {
    Cow::Borrowed(match text {
        "<->" => "\\leftrightarrow",
        "<=>" => "\\Leftrightarrow",
        "<<<" => "\\lll",
        ">>>" => "\\ggg",
        "+-" => "\\pm",
        "-+" => "\\mp",
        "<=" => "\\leq",
        ">=" => "\\geq",
        "!=" => "\\neq",
        "==" => "\\equiv",
        "->" => "\\rightarrow",
        "<-" => "\\leftarrow",
        "=>" => "\\Rightarrow",
        "<<" => "\\ll",
        ">>" => "\\gg",
        "||" => "\\|",
        "$" => "\\$",
        "%" => "\\%",
        "\\" => "\\backslash",
        "(" => "(",
        ")" => ")",
        "[" => "[",
        "]" => "]",
        "+" => "+",
        "-" => "-",
        "=" => "=",
        "<" => "<",
        ">" => ">",
        "|" => "|",
        "/" => "/",
        _ => return Cow::Owned(text.to_string()),
    })
}

fn follows(tokens: &[Token<'_>], index: usize, wanted: Cmd) -> bool {
    index
        .checked_sub(1)
        .and_then(|before| tokens.get(before))
        .is_some_and(
            |token| matches!(token.kind, Kind::Word(word) if lookup(word) == Word::Cmd(wanted)),
        )
}

fn brace_brackets(tokens: &[Token<'_>]) -> Vec<bool> {
    let mut brackets = vec![false; tokens.len()];
    let mut open = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        work::add(1);
        match token.kind {
            Kind::OpenBrace => {
                open.push(index);
                brackets[index] = follows(tokens, index, Cmd::Left);
            }
            Kind::CloseBrace => {
                let after_right = follows(tokens, index, Cmd::Right);
                match open.pop() {
                    Some(partner) => {
                        let fence = brackets[partner] && after_right;
                        brackets[partner] = fence;
                        brackets[index] = fence;
                    }
                    None => brackets[index] = after_right,
                }
            }
            _ => {}
        }
    }
    brackets
}

fn delimiter_of(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "(" => "(",
        ")" => ")",
        "[" => "[",
        "]" => "]",
        "<" => "\\langle",
        ">" => "\\rangle",
        "|" => "|",
        "||" => "\\|",
        "/" => "/",
        "." => ".",
        "\\" => "\\backslash",
        _ => return None,
    })
}

fn apply_script(items: &mut Vec<Item>, slot: Slot, left: bool, operand: Seq) {
    let scriptable = items
        .last()
        .is_some_and(|item| !matches!(item.node, Node::Font(_) | Node::Break | Node::Align));
    let (space_before, node) = match scriptable.then(|| items.pop()).flatten() {
        None => (true, Node::Group(Seq::default())),
        Some(Item {
            node: Node::Letters(mut text),
            space_before,
            ..
        }) if text.chars().nth(1).is_some() => {
            let last = text.pop().unwrap_or_default();
            items.push(Item::new(Node::Letters(text), space_before));
            (false, Node::Letters(last.to_string()))
        }
        Some(item) => (item.space_before, item.node),
    };
    let operand = Some(operand);
    let script = match node {
        Node::Script {
            base,
            mut sub,
            mut sup,
            left: base_left,
        } if base_left == left
            && match slot {
                Slot::Sub => sub.is_none(),
                Slot::Sup => sup.is_none(),
            } =>
        {
            match slot {
                Slot::Sub => sub = operand,
                Slot::Sup => sup = operand,
            }
            Node::Script {
                base,
                sub,
                sup,
                left,
            }
        }
        base => {
            let (sub, sup) = match slot {
                Slot::Sub => (operand, None),
                Slot::Sup => (None, operand),
            };
            Node::Script {
                base: Box::new(Item::new(base, space_before)),
                sub,
                sup,
                left,
            }
        }
    };
    push_node(items, script, space_before);
}

fn bracket_of(node: &Node) -> Option<bool> {
    match node {
        Node::Atom(tex) => match tex.as_ref() {
            "(" | "[" => Some(true),
            ")" | "]" => Some(false),
            _ => None,
        },
        Node::Script {
            base, left: false, ..
        } => bracket_of(&base.node),
        _ => None,
    }
}

fn take_term(items: &mut Vec<Item>) -> Vec<Item> {
    let mut term = Vec::new();
    let mut open = 0usize;
    while let Some(item) = items.pop() {
        work::add(1);
        match bracket_of(&item.node) {
            Some(false) => open += 1,
            Some(true) if open == 0 => {
                items.push(item);
                break;
            }
            Some(true) => open -= 1,
            None => {}
        }
        let continues = item.node.is_glue() && !item.space_before;
        term.push(item);
        if !continues || !items.last().is_some_and(|prev| prev.node.is_glue()) {
            break;
        }
    }
    term.reverse();
    term
}

fn rgb_of(spec: &Seq) -> Option<[u8; 3]> {
    let mut channels = spec.items.iter().filter_map(|item| match &item.node {
        Node::Num(text) => Some(text.parse::<u32>().map_or(255, |n| n.min(255)) as u8),
        _ => None,
    });
    let rgb = [channels.next()?, channels.next()?, channels.next()?];
    channels.next().is_none().then_some(rgb)
}

impl<'t, 's> Parser<'t, 's> {
    fn peek(&self) -> Option<Token<'s>> {
        self.tokens.get(self.pos).copied()
    }

    fn class(&self, token: Token<'s>) -> Class {
        match token.kind {
            Kind::Word(word) => match lookup(word) {
                Word::Letters | Word::Atom(_) | Word::Op(..) => Class::Glue,
                Word::Cmd(Cmd::Script(..)) => Class::Script,
                Word::Cmd(Cmd::Frac(_) | Cmd::Of | Cmd::Right | Cmd::Font(_)) => Class::Stop,
                Word::Cmd(_) => Class::Block,
            },
            Kind::Num(_) | Kind::Sym(_) | Kind::Quote(_) => Class::Glue,
            Kind::Caret | Kind::Underscore | Kind::Prime => Class::Script,
            Kind::OpenBrace => Class::Block,
            Kind::CloseBrace | Kind::Hash | Kind::Amp | Kind::Tilde | Kind::Tick => Class::Stop,
        }
    }

    fn sequence(&mut self, depth: u16, mode: Mode) -> (Seq, Stop) {
        let mut items = Vec::new();
        let stop = loop {
            work::add(1);
            let Some(token) = self.peek() else {
                break Stop::End;
            };
            match token.kind {
                Kind::CloseBrace => {
                    if self.skipped_open == 0 {
                        break Stop::Close;
                    }
                    self.skipped_open -= 1;
                    self.pos += 1;
                }
                Kind::Hash if mode.cells => {
                    self.pos += 1;
                    break Stop::Row;
                }
                Kind::Amp if mode.cells => {
                    self.pos += 1;
                    break Stop::Col;
                }
                Kind::Word(word) if mode.right && matches!(lookup(word), Word::Cmd(Cmd::Right)) => {
                    break Stop::Right;
                }
                _ => self.step(&mut items, depth, token),
            }
        };
        (Seq::from_items(items), stop)
    }

    fn term(&mut self, depth: u16, allow_scripts: bool) -> Seq {
        let mut items = Vec::new();
        let mut block = false;
        let mut open = 0usize;
        while let Some(token) = self.peek() {
            work::add(1);
            let first = items.is_empty();
            match self.class(token) {
                Class::Glue => {
                    match token.kind {
                        Kind::Sym("(" | "[") => open += 1,
                        Kind::Sym(")" | "]") if open == 0 => break,
                        Kind::Sym(")" | "]") => open -= 1,
                        _ => {}
                    }
                    if block || (!first && token.space_before) {
                        break;
                    }
                }
                Class::Script => {
                    if !allow_scripts || first {
                        break;
                    }
                }
                Class::Block => {
                    if !first {
                        break;
                    }
                    block = true;
                }
                Class::Stop => break,
            }
            self.step(&mut items, depth, token);
        }
        Seq::unwrap_group(items)
    }

    fn operand(&mut self, depth: u16, allow_scripts: bool) -> Seq {
        if depth >= MAX_DEPTH {
            return Seq::default();
        }
        self.term(depth + 1, allow_scripts)
    }

    fn step(&mut self, items: &mut Vec<Item>, depth: u16, token: Token<'s>) {
        let space_before = token.space_before;
        self.pos += 1;
        let node = match token.kind {
            Kind::OpenBrace => {
                if depth >= MAX_DEPTH {
                    self.skipped_open += 1;
                    return;
                }
                let (body, stop) = self.sequence(depth + 1, Mode::PLAIN);
                if stop == Stop::Close {
                    self.pos += 1;
                }
                Node::Group(body)
            }
            Kind::CloseBrace => return,
            Kind::Caret => return self.script(items, depth, Slot::Sup, false),
            Kind::Underscore => return self.script(items, depth, Slot::Sub, false),
            Kind::Prime => return self.prime(items),
            Kind::Tilde => Node::Space("\\;"),
            Kind::Tick => Node::Space("\\,"),
            Kind::Hash => Node::Break,
            Kind::Amp => Node::Align,
            Kind::Quote(text) => Node::Text(text.to_string()),
            Kind::Num(text) => Node::Num(text.to_string()),
            Kind::Sym(text) => Node::Atom(sym_tex(text)),
            Kind::Word(word) => match lookup(word) {
                Word::Letters => Node::Letters(word.to_string()),
                Word::Atom(tex) => Node::Atom(Cow::Borrowed(tex)),
                Word::Op(tex, limits) => Node::Op(tex, limits),
                Word::Cmd(cmd) => return self.command(items, depth, cmd, word, space_before),
            },
        };
        push_node(items, node, space_before);
    }

    fn script(&mut self, items: &mut Vec<Item>, depth: u16, slot: Slot, left: bool) {
        let operand = self.operand(depth, false);
        apply_script(items, slot, left, operand);
    }

    fn prime(&mut self, items: &mut Vec<Item>) {
        if let Some(last) = items.last_mut()
            && let Node::Script {
                sup: Some(sup),
                left: false,
                ..
            } = &mut last.node
            && sup
                .items
                .iter()
                .all(|item| matches!(&item.node, Node::Atom(tex) if tex == PRIME))
        {
            sup.items.push(Item::atom(PRIME));
            last.height = last.node.height();
            return;
        }
        apply_script(items, Slot::Sup, false, Seq::single(Item::atom(PRIME)));
    }

    fn command(
        &mut self,
        items: &mut Vec<Item>,
        depth: u16,
        cmd: Cmd,
        word: &str,
        space_before: bool,
    ) {
        let node = match cmd {
            Cmd::Font(kind) => Node::Font(kind),
            Cmd::Of => Node::Letters(word.to_string()),
            _ if depth >= MAX_DEPTH => return,
            Cmd::Script(slot, left) => return self.script(items, depth, slot, left),
            Cmd::Frac(kind) => {
                let term = take_term(items);
                let space_before = term.first().is_none_or(|item| item.space_before);
                let num = Seq::unwrap_group(term);
                let den = self.operand(depth, true);
                let node = Node::Frac { kind, num, den };
                return push_node(items, node, space_before);
            }
            Cmd::Sqrt => {
                let index = self.root_index(items);
                let body = self.operand(depth, true);
                Node::Sqrt { index, body }
            }
            Cmd::Root => {
                let index = self.operand(depth, false);
                if matches!(self.peek().map(|t| t.kind), Some(Kind::Word(w)) if w.eq_ignore_ascii_case("of"))
                {
                    self.pos += 1;
                }
                let body = self.operand(depth, true);
                Node::Sqrt {
                    index: Some(index),
                    body,
                }
            }
            Cmd::Left => self.fenced(depth),
            Cmd::Right => match self.delimiter() {
                Some(".") | None => return,
                Some(delimiter) => Node::Atom(Cow::Borrowed(delimiter)),
            },
            Cmd::Env(kind) => {
                let rows = self.environment(depth);
                Node::Env { kind, rows }
            }
            Cmd::Decor(kind) => {
                let body = self.operand(depth, false);
                Node::Decor { kind, body }
            }
            Cmd::Not => {
                return self.prefixed(items, depth, space_before, |tex| {
                    let gap = if tex.starts_with(|c: char| c.is_ascii_alphabetic()) {
                        " "
                    } else {
                        ""
                    };
                    format!("{{\\not{gap}{tex}}}")
                });
            }
            Cmd::Bigg => {
                return self.prefixed(items, depth, space_before, |tex| {
                    if matches!(tex, "(" | ")" | "[" | "]") || DELIMITERS.contains(&tex) {
                        format!("\\bigg{tex}")
                    } else {
                        tex.to_string()
                    }
                });
            }
            Cmd::Color => {
                let spec = self.operand(depth, false);
                let body = self.operand(depth, true);
                match rgb_of(&spec) {
                    Some(rgb) => Node::Color { rgb, body },
                    None => Node::Group(body),
                }
            }
            Cmd::Rel | Cmd::BuildRel => {
                let arrow = self.operand(depth, false);
                let over = self.operand(depth, false);
                let under = matches!(cmd, Cmd::Rel).then(|| self.operand(depth, false));
                Node::Stack {
                    over,
                    under,
                    body: arrow,
                }
            }
            Cmd::Ladder => {
                let rows = self.environment(depth);
                Node::Env {
                    kind: EnvKind::Array('c'),
                    rows,
                }
            }
            Cmd::LongDiv => self.long_division(depth),
        };
        push_node(items, node, space_before);
    }

    fn prefixed(
        &mut self,
        items: &mut Vec<Item>,
        depth: u16,
        space_before: bool,
        decorate: impl Fn(&str) -> String,
    ) {
        let operand = self.operand(depth, false);
        let mut rest = operand.items.into_iter();
        if let Some(first) = rest.next() {
            let node = match first.node {
                Node::Atom(tex) => Node::Atom(Cow::Owned(decorate(&tex))),
                other => other,
            };
            push_node(items, node, space_before);
        }
        for item in rest {
            items.push(item);
        }
    }

    fn root_index(&mut self, items: &mut Vec<Item>) -> Option<Seq> {
        let takes_index = matches!(
            items.last(),
            Some(Item {
                node: Node::Script {
                    base,
                    sub: None,
                    sup: Some(_),
                    left: false,
                },
                ..
            }) if base.node.is_blank()
        );
        if !takes_index {
            return None;
        }
        match items.pop()?.node {
            Node::Script { sup, .. } => sup,
            _ => None,
        }
    }

    fn delimiter(&mut self) -> Option<&'static str> {
        let token = self.peek()?;
        let found = match token.kind {
            Kind::Sym(symbol) => delimiter_of(symbol)?,
            Kind::OpenBrace if self.brace_brackets.get(self.pos) == Some(&true) => "\\{",
            Kind::CloseBrace if self.brace_brackets.get(self.pos) == Some(&true) => "\\}",
            Kind::Word(word) => match lookup(word) {
                Word::Atom(tex) => DELIMITERS.iter().copied().find(|d| *d == tex)?,
                _ => return None,
            },
            _ => return None,
        };
        self.pos += 1;
        Some(found)
    }

    fn fenced(&mut self, depth: u16) -> Node {
        let open = self.delimiter().unwrap_or(".");
        let (body, stop) = self.sequence(
            depth + 1,
            Mode {
                right: true,
                cells: false,
            },
        );
        let close = if stop == Stop::Right {
            self.pos += 1;
            self.delimiter().unwrap_or(".")
        } else {
            "."
        };
        Node::Fenced { open, close, body }
    }

    fn environment(&mut self, depth: u16) -> Vec<Vec<Seq>> {
        if !matches!(self.peek().map(|token| token.kind), Some(Kind::OpenBrace)) {
            return vec![vec![self.operand(depth, false)]];
        }
        self.pos += 1;
        let mut rows = Vec::new();
        let mut row = Vec::new();
        loop {
            let (cell, stop) = self.sequence(
                depth + 1,
                Mode {
                    right: false,
                    cells: true,
                },
            );
            row.push(cell);
            match stop {
                Stop::Col => {}
                Stop::Row => rows.push(std::mem::take(&mut row)),
                Stop::Close => {
                    self.pos += 1;
                    break;
                }
                Stop::End | Stop::Right => break,
            }
        }
        let trailing_empty = row.len() == 1 && row.iter().all(Seq::is_empty);
        if !(trailing_empty && !rows.is_empty()) {
            rows.push(row);
        }
        rows
    }

    fn long_division(&mut self, depth: u16) -> Node {
        let divisor = self.operand(depth, false);
        let quotient = self.operand(depth, false);
        let mut rows = self.environment(depth);
        let mut first = if rows.is_empty() {
            Vec::new()
        } else {
            rows.remove(0)
        };
        let dividend = if first.is_empty() {
            Seq::default()
        } else {
            first.remove(0)
        };
        let mut bracket = vec![Item::atom(")"), Item::new(Node::Space("\\,"), false)];
        bracket.extend(dividend.items);
        let mut head = divisor.items;
        head.push(Item::new(
            Node::Decor {
                kind: super::words::DecorKind::Overline,
                body: Seq::from_items(bracket),
            },
            false,
        ));
        let mut all = vec![vec![quotient], vec![Seq::from_items(head)]];
        all.extend(rows);
        Node::Env {
            kind: EnvKind::Array('r'),
            rows: all,
        }
    }
}

#[cfg(test)]
#[path = "parser.test.rs"]
mod tests;

use std::borrow::Cow;

use super::words::DecorKind;
use super::words::EnvKind;
use super::words::FontKind;
use super::words::FracKind;

pub(super) const MAX_DEPTH: u16 = 64;

#[derive(Debug, Default)]
pub(super) struct Seq {
    pub(super) items: Vec<Item>,
    pub(super) height: u16,
}

#[derive(Debug)]
pub(super) struct Item {
    pub(super) node: Node,
    pub(super) space_before: bool,
    pub(super) height: u16,
}

#[derive(Debug)]
pub(super) enum Node {
    Letters(String),
    Num(String),
    Atom(Cow<'static, str>),
    Text(String),
    Op(&'static str, bool),
    Space(&'static str),
    Group(Seq),
    Frac {
        kind: FracKind,
        num: Seq,
        den: Seq,
    },
    Sqrt {
        index: Option<Seq>,
        body: Seq,
    },
    Script {
        base: Box<Item>,
        sub: Option<Seq>,
        sup: Option<Seq>,
        left: bool,
    },
    Fenced {
        open: &'static str,
        close: &'static str,
        body: Seq,
    },
    Env {
        kind: EnvKind,
        rows: Vec<Vec<Seq>>,
    },
    Decor {
        kind: DecorKind,
        body: Seq,
    },
    Stack {
        over: Seq,
        under: Option<Seq>,
        body: Seq,
    },
    Color {
        rgb: [u8; 3],
        body: Seq,
    },
    Font(FontKind),
    Break,
    Align,
}

fn height_of(seq: &Option<Seq>) -> u16 {
    seq.as_ref().map_or(0, |seq| seq.height)
}

impl Seq {
    pub(super) fn from_items(items: Vec<Item>) -> Self {
        let height = items.iter().map(|item| item.height).max().unwrap_or(0);
        Self { items, height }
    }

    pub(super) fn unwrap_group(mut items: Vec<Item>) -> Self {
        if let [
            Item {
                node: Node::Group(_),
                ..
            },
        ] = items.as_slice()
            && let Some(Item {
                node: Node::Group(inner),
                ..
            }) = items.pop()
        {
            return inner;
        }
        Self::from_items(items)
    }

    pub(super) fn single(item: Item) -> Self {
        Self::from_items(vec![item])
    }

    pub(super) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub(super) fn is_single_glyph(&self) -> bool {
        match self.items.as_slice() {
            [item] => match &item.node {
                Node::Letters(text) | Node::Num(text) => text.chars().count() == 1,
                Node::Atom(_) => true,
                _ => false,
            },
            _ => false,
        }
    }
}

impl Item {
    pub(super) fn new(node: Node, space_before: bool) -> Self {
        let height = node.height();
        Self {
            node,
            space_before,
            height,
        }
    }

    pub(super) fn atom(tex: &'static str) -> Self {
        Self::new(Node::Atom(Cow::Borrowed(tex)), false)
    }
}

impl Node {
    pub(super) fn height(&self) -> u16 {
        let children = match self {
            Self::Group(seq) => seq.height,
            Self::Frac { num, den, .. } => num.height.max(den.height),
            Self::Sqrt { index, body } => body.height.max(height_of(index)),
            Self::Script { base, sub, sup, .. } => {
                base.height.max(height_of(sub)).max(height_of(sup))
            }
            Self::Fenced { body, .. } | Self::Decor { body, .. } | Self::Color { body, .. } => {
                body.height
            }
            Self::Stack { over, under, body } => over.height.max(height_of(under)).max(body.height),
            Self::Env { rows, .. } => rows
                .iter()
                .flatten()
                .map(|cell| cell.height)
                .max()
                .unwrap_or(0),
            _ => 0,
        };
        children.saturating_add(1)
    }

    pub(super) fn is_glue(&self) -> bool {
        match self {
            Self::Letters(_) | Self::Num(_) | Self::Atom(_) | Self::Op(..) | Self::Text(_) => true,
            Self::Script { base, left, .. } => !left && base.node.is_glue(),
            _ => false,
        }
    }

    pub(super) fn is_blank(&self) -> bool {
        match self {
            Self::Space(_) => true,
            Self::Group(seq) => seq.is_empty(),
            _ => false,
        }
    }

    pub(super) fn dissolve(self, out: &mut Vec<Item>) {
        match self {
            Self::Group(seq)
            | Self::Fenced { body: seq, .. }
            | Self::Decor { body: seq, .. }
            | Self::Color { body: seq, .. } => out.extend(seq.items),
            Self::Frac { num, den, .. } => {
                out.extend(num.items);
                out.push(Item::atom("/"));
                out.extend(den.items);
            }
            Self::Sqrt { index, body } => {
                out.extend(index.into_iter().flat_map(|seq| seq.items));
                out.extend(body.items);
            }
            Self::Script { base, sub, sup, .. } => {
                out.push(*base);
                out.extend(sub.into_iter().flat_map(|seq| seq.items));
                out.extend(sup.into_iter().flat_map(|seq| seq.items));
            }
            Self::Stack { over, under, body } => {
                out.extend(body.items);
                out.extend(over.items);
                out.extend(under.into_iter().flat_map(|seq| seq.items));
            }
            Self::Env { rows, .. } => {
                for cell in rows.into_iter().flatten() {
                    out.extend(cell.items);
                    out.push(Item::new(Node::Space("\\;"), false));
                }
            }
            leaf => out.push(Item::new(leaf, false)),
        }
    }
}

pub(super) fn push_node(items: &mut Vec<Item>, node: Node, space_before: bool) {
    if node.height() > MAX_DEPTH {
        let start = items.len();
        node.dissolve(items);
        if let Some(first) = items.get_mut(start) {
            first.space_before = space_before;
        }
    } else {
        items.push(Item::new(node, space_before));
    }
}

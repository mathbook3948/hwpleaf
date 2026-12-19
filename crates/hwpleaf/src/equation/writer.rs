use super::lexer::is_blank;
use super::tree::Item;
use super::tree::Node;
use super::tree::Seq;
use super::words::EnvKind;
use super::words::FontKind;
use super::words::FracKind;
use crate::work;

struct Out {
    buffer: String,
    after_control_word: bool,
    takes_optional_argument: bool,
    font: FontKind,
}

impl Out {
    fn new() -> Self {
        Self {
            buffer: String::new(),
            after_control_word: false,
            takes_optional_argument: false,
            font: FontKind::Italic,
        }
    }

    fn push(&mut self, piece: &str) {
        let Some(first) = piece.chars().next() else {
            return;
        };
        if self.after_control_word && first.is_ascii_alphabetic() {
            self.buffer.push(' ');
        }
        if self.takes_optional_argument && first == '[' {
            self.buffer.push_str("{}");
        }
        self.buffer.push_str(piece);
        self.after_control_word = ends_with_control_word(piece);
        self.takes_optional_argument = piece.ends_with("\\\\")
            || piece.ends_with("\\\\ ")
            || (piece.starts_with("\\begin{") && piece.ends_with('}'));
    }

    fn braced(&mut self, seq: &Seq) {
        self.push("{");
        let before = self.buffer.len();
        self.seq(seq);
        if self.buffer.len() == before {
            self.push("{}");
        }
        self.push("}");
    }

    fn seq(&mut self, seq: &Seq) {
        let inherited = self.font;
        let mut font = inherited;
        let mut wrapped: Option<FontKind> = None;
        for item in &seq.items {
            work::add(1);
            match &item.node {
                Node::Font(kind) => {
                    self.close_font(&mut wrapped);
                    font = *kind;
                }
                Node::Break | Node::Align => {
                    self.close_font(&mut wrapped);
                    self.node(&item.node);
                }
                _ => {
                    if font != inherited && wrapped != Some(font) {
                        self.close_font(&mut wrapped);
                        self.push(match font {
                            FontKind::Bold => "\\mathbf{",
                            FontKind::Roman => "\\mathrm{",
                            FontKind::Italic => "\\mathit{",
                        });
                        wrapped = Some(font);
                    }
                    self.font = font;
                    self.node(&item.node);
                    self.font = inherited;
                }
            }
        }
        self.close_font(&mut wrapped);
    }

    fn close_font(&mut self, wrapped: &mut Option<FontKind>) {
        if wrapped.take().is_some() {
            self.push("}");
        }
    }

    fn base(&mut self, item: &Item) {
        if matches!(item.node, Node::Script { .. }) {
            self.push("{");
            self.node(&item.node);
            self.push("}");
        } else {
            self.node(&item.node);
        }
    }

    fn scripts(&mut self, sub: &Option<Seq>, sup: &Option<Seq>) {
        if let Some(sub) = sub {
            self.push("_");
            self.braced(sub);
        }
        if let Some(sup) = sup {
            self.push("^");
            self.braced(sup);
        }
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Letters(text) => self.letters(text),
            Node::Num(text) => self.push(text),
            Node::Atom(tex) => self.push(tex),
            Node::Op(tex, _) => self.push(tex),
            Node::Space(tex) => self.push(tex),
            Node::Text(text) => self.text(text),
            Node::Group(seq) => self.braced(seq),
            Node::Frac { kind, num, den } => {
                self.push(match kind {
                    FracKind::Over => "\\frac",
                    FracKind::Atop => "\\genfrac{}{}{0pt}{}",
                    FracKind::Choose => "\\binom",
                });
                self.braced(num);
                self.braced(den);
            }
            Node::Sqrt { index, body } => {
                self.push("\\sqrt");
                if let Some(index) = index {
                    let mut inner = Out::new();
                    inner.font = self.font;
                    inner.seq(index);
                    if !inner.buffer.is_empty() {
                        self.push("[");
                        if inner.buffer.starts_with('{') || inner.buffer.contains(']') {
                            self.push("{");
                            self.push(&inner.buffer);
                            self.push("}");
                        } else {
                            self.push(&inner.buffer);
                        }
                        self.push("]");
                    }
                }
                self.braced(body);
            }
            Node::Script {
                base,
                sub,
                sup,
                left,
            } => {
                if *left {
                    self.push("{}");
                    self.scripts(sub, sup);
                    self.base(base);
                } else {
                    self.base(base);
                    if matches!(base.node, Node::Op(_, true)) {
                        self.push("\\limits");
                    }
                    self.scripts(sub, sup);
                }
            }
            Node::Fenced { open, close, body } => {
                self.push("\\left");
                self.push(open);
                self.seq(body);
                self.push("\\right");
                self.push(close);
            }
            Node::Env { kind, rows } => self.environment(*kind, rows),
            Node::Decor { kind, body } => {
                let (single, wide) = kind.commands();
                self.push(if body.is_single_glyph() { single } else { wide });
                self.braced(body);
            }
            Node::Stack { over, under, body } => {
                self.push("\\overset");
                self.braced(over);
                self.push("{");
                if let Some(under) = under {
                    self.push("\\underset");
                    self.braced(under);
                }
                self.braced(body);
                self.push("}");
            }
            Node::Color { rgb, body } => {
                let [r, g, b] = rgb;
                self.push(&format!("\\textcolor{{#{r:02x}{g:02x}{b:02x}}}"));
                self.braced(body);
            }
            Node::Font(_) => {}
            Node::Break => self.push("\\\\"),
            Node::Align => self.push("\\;"),
        }
    }

    fn text(&mut self, text: &str) {
        let mut run = String::new();
        for c in text.chars() {
            work::add(1);
            if is_blank(c) {
                if c.is_whitespace() {
                    run.push(' ');
                }
                continue;
            }
            let math = match c {
                '\\' => Some("\\backslash"),
                '^' => Some("\\hat{}"),
                '~' => Some("\\tilde{}"),
                _ if c.is_ascii() || c.is_alphabetic() => None,
                _ => Some(""),
            };
            let Some(tex) = math else {
                escape_into(&mut run, c);
                continue;
            };
            self.flush_text(&mut run);
            if tex.is_empty() {
                self.push(c.encode_utf8(&mut [0; 4]));
            } else {
                self.push(tex);
            }
        }
        self.flush_text(&mut run);
    }

    fn letters(&mut self, text: &str) {
        if text.is_ascii() {
            return self.push(text);
        }
        let mut run = String::new();
        let mut in_text = false;
        for c in text.chars() {
            work::add(1);
            let wide = is_text_script(c);
            if wide != in_text {
                self.flush_letters(&mut run, in_text);
                in_text = wide;
            }
            run.push(c);
        }
        self.flush_letters(&mut run, in_text);
    }

    fn flush_letters(&mut self, run: &mut String, in_text: bool) {
        if in_text {
            self.flush_text(run);
        } else {
            self.push(run);
            run.clear();
        }
    }

    fn flush_text(&mut self, run: &mut String) {
        if !run.is_empty() {
            self.push("\\text{");
            self.push(run);
            self.push("}");
            run.clear();
        }
    }

    fn environment(&mut self, kind: EnvKind, rows: &[Vec<Seq>]) {
        let name = match kind {
            EnvKind::Matrix => "matrix",
            EnvKind::PMatrix => "pmatrix",
            EnvKind::BMatrix => "bmatrix",
            EnvKind::VMatrix => "vmatrix",
            EnvKind::Cases => "cases",
            EnvKind::Aligned => "aligned",
            EnvKind::Array(_) => "array",
        };
        self.push(&format!("\\begin{{{name}}}"));
        if let EnvKind::Array(align) = kind {
            let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
            self.push("{");
            for _ in 0..columns {
                work::add(1);
                self.push(&align.to_string());
            }
            self.push("}");
        }
        let before = self.buffer.len();
        for (index, row) in rows.iter().enumerate() {
            if index > 0 {
                self.push(" \\\\ ");
            }
            for (column, cell) in row.iter().enumerate() {
                if column > 0 {
                    self.push(" & ");
                }
                self.seq(cell);
            }
        }
        if self.buffer.len() == before {
            self.push("{}");
        }
        self.push("\\end{");
        self.push(name);
        self.push("}");
    }
}

fn ends_with_control_word(piece: &str) -> bool {
    let stem = piece.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    stem.len() < piece.len() && stem.ends_with('\\') && !stem.ends_with("\\\\")
}

fn is_text_script(c: char) -> bool {
    matches!(u32::from(c), 0x1100..=0x11FF | 0x2E80..)
}

fn escape_into(out: &mut String, c: char) {
    match c {
        '{' => out.push_str("\\{"),
        '}' => out.push_str("\\}"),
        '$' => out.push_str("\\$"),
        '&' => out.push_str("\\&"),
        '#' => out.push_str("\\#"),
        '%' => out.push_str("\\%"),
        '_' => out.push_str("\\_"),
        other => out.push(other),
    }
}

pub(super) fn write(seq: &Seq) -> String {
    let mut out = Out::new();
    out.seq(seq);
    if out.buffer.is_empty() {
        out.buffer.push_str("{}");
    }
    out.buffer
}

#[cfg(test)]
#[path = "writer.test.rs"]
mod tests;

mod numbers;
mod shapes;
mod tables;

use std::collections::HashMap;
use std::collections::HashSet;

use crate::model;
use crate::model::Block;
use crate::model::Inline;
use crate::model::Marker;
use crate::model::Role;
use crate::model::TextStyle;
use crate::model::Vertical;
use crate::source;
use crate::source::AutoNumberKind;
use crate::source::Baseline;
use crate::source::Control;
use crate::source::FieldKind;
use crate::source::Heading;
use crate::source::NumberFormat;
use crate::source::Numbering;

const MAX_HEADING_LEVEL: u8 = 6;

/// Turns the source model of a document into its Markdown model.
pub(crate) fn convert(document: &source::Document) -> model::Document {
    let mut converter = Converter {
        source: document,
        notes: Vec::new(),
        anchors: link_targets(document),
        counters: HashMap::new(),
        outline: None,
        in_note: false,
    };
    let mut blocks = Vec::new();
    for (index, section) in document.sections.iter().enumerate() {
        converter.outline = section.outline_numbering;
        if index > 0 {
            blocks.push(Block::PageBreak);
        }
        converter.paragraphs(&section.paragraphs, true, &mut blocks);
    }
    model::Document {
        blocks,
        notes: converter.notes,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum CounterKey {
    Outline(usize),
    List(usize),
}

#[derive(Debug, Default)]
struct Counter {
    numbers: Vec<u32>,
    started: Vec<bool>,
}

struct Converter<'s> {
    source: &'s source::Document,
    notes: Vec<model::Note>,
    anchors: HashSet<String>,
    counters: HashMap<CounterKey, Counter>,
    outline: Option<usize>,
    in_note: bool,
}

#[derive(Debug, Default)]
struct Around {
    before: Vec<Block>,
    after: Vec<Block>,
}

struct Frame {
    target: Option<String>,
    inlines: Vec<Inline>,
}

impl Converter<'_> {
    fn paragraphs(&mut self, paragraphs: &[source::Paragraph], top: bool, out: &mut Vec<Block>) {
        for paragraph in paragraphs {
            crate::work::add(1);
            self.paragraph(paragraph, top, out);
        }
    }

    fn paragraph(&mut self, paragraph: &source::Paragraph, top: bool, out: &mut Vec<Block>) {
        let shape = self.source.para_shapes.get(paragraph.para_shape);
        if top
            && (paragraph.starts_page
                || paragraph.page_break
                || shape.is_some_and(|s| s.page_break_before))
        {
            out.push(Block::PageBreak);
        }
        let role = self.role(paragraph);
        let mut around = Around::default();
        let inlines = self.inlines(&paragraph.content, &mut around);
        out.append(&mut around.before);
        if !inlines.is_empty() {
            out.push(Block::Paragraph(model::Paragraph { role, inlines }));
        }
        out.append(&mut around.after);
    }

    fn role(&mut self, paragraph: &source::Paragraph) -> Role {
        let shape = self.source.para_shapes.get(paragraph.para_shape);
        let heading = shape.map_or(Heading::None, |shape| shape.heading);
        match heading {
            Heading::Outline { level } => {
                let label = self
                    .outline
                    .and_then(|numbering| {
                        self.label(
                            CounterKey::Outline(numbering),
                            numbering,
                            usize::from(level),
                        )
                    })
                    .filter(|label| !label.is_empty());
                Role::Heading {
                    level: heading_level(usize::from(level).saturating_add(1)),
                    label,
                }
            }
            Heading::Number { numbering, level } => {
                match numbering.filter(|numbering| *numbering < self.source.numberings.len()) {
                    Some(numbering) => {
                        let depth = level;
                        let label =
                            self.label(CounterKey::List(numbering), numbering, usize::from(level));
                        Role::ListItem {
                            depth,
                            marker: marker_of(label),
                        }
                    }
                    None => self.style_role(paragraph),
                }
            }
            Heading::Bullet { level, .. } => Role::ListItem {
                depth: level,
                marker: Marker::Bullet,
            },
            Heading::None => self.style_role(paragraph),
        }
    }

    fn style_role(&self, paragraph: &source::Paragraph) -> Role {
        let level = self.source.styles.get(paragraph.style).and_then(|style| {
            outline_level(&style.name).or_else(|| outline_level(&style.english_name))
        });
        match level {
            Some(level) => Role::Heading {
                level: heading_level(level),
                label: None,
            },
            None => Role::Body,
        }
    }

    fn label(&mut self, key: CounterKey, numbering: usize, level: usize) -> Option<String> {
        let definition: &Numbering = self.source.numberings.get(numbering)?;
        let level = level.min(definition.levels.len().checked_sub(1)?);
        let counter = self.counters.entry(key).or_default();
        let size = definition.levels.len();
        counter.numbers.resize(size, 0);
        counter.started.resize(size, false);
        for (at, above) in definition.levels.iter().enumerate().take(level) {
            if let (Some(started), Some(number)) =
                (counter.started.get_mut(at), counter.numbers.get_mut(at))
                && !*started
            {
                *started = true;
                *number = above.start;
            }
        }
        if let (Some(started), Some(number), Some(own)) = (
            counter.started.get_mut(level),
            counter.numbers.get_mut(level),
            definition.levels.get(level),
        ) {
            *number = if *started {
                number.saturating_add(1)
            } else {
                own.start
            };
            *started = true;
        }
        for started in counter.started.iter_mut().skip(level.saturating_add(1)) {
            *started = false;
        }
        let formats: Vec<NumberFormat> = definition.levels.iter().map(|l| l.number).collect();
        let text = numbers::label(
            &definition.levels.get(level)?.format,
            &formats,
            &counter.numbers,
            level,
        );
        Some(text)
    }

    fn style_of(&self, char_shape: usize, in_link: bool) -> TextStyle {
        let Some(shape) = self.source.char_shapes.get(char_shape) else {
            return TextStyle::default();
        };
        TextStyle {
            bold: shape.bold,
            italic: shape.italic,
            strike: shape.strike,
            underline: shape.underline && !in_link,
            vertical: match shape.vertical {
                Baseline::Normal => Vertical::Baseline,
                Baseline::Superscript => Vertical::Superscript,
                Baseline::Subscript => Vertical::Subscript,
            },
            code: false,
        }
    }

    fn inlines(&mut self, content: &[source::Inline], around: &mut Around) -> Vec<Inline> {
        let mut frames = vec![Frame {
            target: None,
            inlines: Vec::new(),
        }];
        for inline in content {
            let in_link = frames.iter().any(|frame| frame.target.is_some());
            match inline {
                source::Inline::Text { text, char_shape } => {
                    let style = self.style_of(*char_shape, in_link);
                    push(
                        &mut frames,
                        Inline::Text {
                            text: text.clone(),
                            style,
                        },
                    );
                }
                source::Inline::LineBreak => push(&mut frames, Inline::LineBreak),
                source::Inline::Tab => push(
                    &mut frames,
                    Inline::Text {
                        text: "\t".to_string(),
                        style: TextStyle::default(),
                    },
                ),
                source::Inline::Control(control) => match &**control {
                    Control::FieldBegin(field) => {
                        let target = match &field.kind {
                            FieldKind::Hyperlink { target } if !target.is_empty() => {
                                Some(target.clone())
                            }
                            FieldKind::Hyperlink { .. }
                            | FieldKind::ClickHere
                            | FieldKind::Other(_) => None,
                        };
                        frames.push(Frame {
                            target,
                            inlines: Vec::new(),
                        });
                    }
                    Control::FieldEnd => close(&mut frames),
                    other => {
                        let produced = self.control(other, around);
                        for inline in produced {
                            push(&mut frames, inline);
                        }
                    }
                },
            }
        }
        while frames.len() > 1 {
            close(&mut frames);
        }
        frames.pop().map(|frame| frame.inlines).unwrap_or_default()
    }

    fn control(&mut self, control: &Control, around: &mut Around) -> Vec<Inline> {
        match control {
            Control::Table(table) => {
                self.table(table, &mut around.after);
                Vec::new()
            }
            Control::Shape(shape) => self.shape(shape, around),
            Control::Equation {
                script, caption, ..
            } => {
                let mut inlines = Vec::new();
                let script = script.trim();
                if !script.is_empty() {
                    inlines.push(match crate::equation::equation_to_latex(script) {
                        Some(latex) => Inline::Math(latex),
                        None => Inline::Text {
                            text: script.to_string(),
                            style: TextStyle {
                                code: true,
                                ..TextStyle::default()
                            },
                        },
                    });
                }
                self.paragraphs(&caption.paragraphs, false, &mut around.after);
                inlines
            }
            Control::Note { paragraphs, .. } => {
                let index = self.notes.len();
                self.notes.push(model::Note { blocks: Vec::new() });
                let outer = std::mem::replace(&mut self.in_note, true);
                let mut blocks = Vec::new();
                self.paragraphs(paragraphs, false, &mut blocks);
                self.in_note = outer;
                if let Some(note) = self.notes.get_mut(index) {
                    note.blocks = blocks;
                }
                vec![Inline::NoteRef(index)]
            }
            Control::Bookmark(name) if self.anchors.contains(&format!("#{name}")) => {
                vec![Inline::Anchor(name.clone())]
            }
            Control::AutoNumber { kind, number } => {
                if matches!(
                    kind,
                    AutoNumberKind::Figure
                        | AutoNumberKind::Table
                        | AutoNumberKind::Equation
                        | AutoNumberKind::Other
                ) {
                    vec![Inline::Text {
                        text: number.to_string(),
                        style: TextStyle::default(),
                    }]
                } else {
                    Vec::new()
                }
            }
            Control::Bookmark(_)
            | Control::HeaderFooter { .. }
            | Control::Hidden { .. }
            | Control::FieldBegin(_)
            | Control::FieldEnd => Vec::new(),
        }
    }
}

fn push(frames: &mut [Frame], inline: Inline) {
    if let Some(frame) = frames.last_mut() {
        frame.inlines.push(inline);
    }
}

fn close(frames: &mut Vec<Frame>) {
    if frames.len() < 2 {
        return;
    }
    let Some(frame) = frames.pop() else {
        return;
    };
    match frame.target {
        Some(target) if !frame.inlines.is_empty() => push(
            frames,
            Inline::Link {
                target,
                inlines: frame.inlines,
            },
        ),
        _ => {
            for inline in frame.inlines {
                push(frames, inline);
            }
        }
    }
}

fn heading_level(level: usize) -> u8 {
    u8::try_from(level.clamp(1, usize::from(MAX_HEADING_LEVEL))).unwrap_or(MAX_HEADING_LEVEL)
}

fn marker_of(label: Option<String>) -> Marker {
    let Some(label) = label else {
        return Marker::Label(String::new());
    };
    match label
        .strip_suffix('.')
        .and_then(|digits| digits.parse::<u32>().ok())
    {
        Some(number) if label == format!("{number}.") => Marker::Number(number),
        _ => Marker::Label(label),
    }
}

fn outline_level(name: &str) -> Option<usize> {
    let rest = name
        .strip_prefix("개요")
        .or_else(|| name.strip_prefix("Outline"))?;
    let level: usize = rest.trim().parse().ok()?;
    (1..=10).contains(&level).then_some(level)
}

fn link_targets(document: &source::Document) -> HashSet<String> {
    let mut targets = HashSet::new();
    for section in &document.sections {
        collect_targets(&section.paragraphs, &mut targets);
    }
    targets
}

fn collect_targets(paragraphs: &[source::Paragraph], targets: &mut HashSet<String>) {
    for paragraph in paragraphs {
        for inline in &paragraph.content {
            let source::Inline::Control(control) = inline else {
                continue;
            };
            match &**control {
                Control::FieldBegin(field) => {
                    if let FieldKind::Hyperlink { target } = &field.kind
                        && target.starts_with('#')
                    {
                        targets.insert(target.clone());
                    }
                }
                Control::Table(table) => {
                    for cell in &table.cells {
                        collect_targets(&cell.paragraphs, targets);
                    }
                    collect_targets(&table.caption.paragraphs, targets);
                }
                Control::Shape(shape) => collect_shape_targets(shape, targets),
                Control::Note { paragraphs, .. } => collect_targets(paragraphs, targets),
                Control::Equation { caption, .. } => collect_targets(&caption.paragraphs, targets),
                _ => {}
            }
        }
    }
}

fn collect_shape_targets(shape: &source::Shape, targets: &mut HashSet<String>) {
    collect_targets(&shape.paragraphs, targets);
    collect_targets(&shape.caption.paragraphs, targets);
    if let source::ShapeKind::Group(children) = &shape.kind {
        for child in children {
            collect_shape_targets(child, targets);
        }
    }
}

#[cfg(test)]
#[path = "convert.test.rs"]
mod tests;

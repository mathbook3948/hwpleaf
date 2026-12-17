mod numbers;
mod shapes;
mod tables;

use std::collections::HashMap;
use std::collections::HashSet;

use crate::budget::Budget;
use crate::error::Error;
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

/// Turns the source model of a document into its Markdown model, charging every node it builds
/// to `budget`.
pub(crate) fn convert(
    document: &source::Document,
    budget: &mut Budget,
) -> Result<model::Document, Error> {
    let anchors = link_targets(document, budget);
    let style_levels = style_levels(document, budget);
    let mut converter = Converter {
        source: document,
        budget,
        notes: Vec::new(),
        anchors,
        style_levels,
        counters: HashMap::new(),
        outline: None,
        in_note: false,
    };
    let mut blocks = Vec::new();
    for (index, section) in document.sections.iter().enumerate() {
        converter.outline = section.outline_numbering;
        if index > 0 {
            converter.block(&mut blocks, Block::PageBreak);
        }
        converter.paragraphs(&section.paragraphs, true, &mut blocks);
    }
    let notes = converter.notes;
    budget.check()?;
    Ok(model::Document { blocks, notes })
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
    budget: &'s mut Budget,
    notes: Vec<model::Note>,
    anchors: HashSet<String>,
    style_levels: Vec<Option<usize>>,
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
    fn block(&mut self, out: &mut Vec<Block>, block: Block) {
        let heap = match &block {
            Block::Paragraph(paragraph) => match &paragraph.role {
                Role::Heading {
                    label: Some(label), ..
                } => label.capacity(),
                Role::ListItem {
                    marker: Marker::Label(label),
                    ..
                } => label.capacity(),
                Role::Body | Role::Heading { .. } | Role::ListItem { .. } => 0,
            },
            Block::Table(_) | Block::PageBreak => 0,
        };
        if self.budget.node::<Block>(heap) {
            out.push(block);
        }
    }

    fn put(&mut self, frames: &mut [Frame], inline: Inline) {
        let heap = match &inline {
            Inline::Text { text, .. } => text.capacity(),
            Inline::Link { target, .. } => target.capacity(),
            Inline::Anchor(name) => name.capacity(),
            Inline::Math { latex, .. } => latex.capacity(),
            Inline::Ruby { base, reading } => base.capacity().saturating_add(reading.capacity()),
            Inline::Image { alt, target } => alt
                .capacity()
                .saturating_add(target.as_ref().map_or(0, String::capacity)),
            Inline::LineBreak | Inline::NoteRef(_) => 0,
        };
        if self.budget.node::<Inline>(heap) {
            push(frames, inline);
        }
    }

    fn close(&mut self, frames: &mut Vec<Frame>, links: &mut usize) {
        if frames.len() < 2 {
            return;
        }
        let Some(frame) = frames.pop() else {
            return;
        };
        match frame.target {
            Some(target) if !frame.inlines.is_empty() => {
                *links = links.saturating_sub(1);
                self.put(
                    frames,
                    Inline::Link {
                        target,
                        inlines: frame.inlines,
                    },
                );
            }
            Some(_) => *links = links.saturating_sub(1),
            None => {
                for inline in frame.inlines {
                    push(frames, inline);
                }
            }
        }
    }

    fn paragraphs(&mut self, paragraphs: &[source::Paragraph], top: bool, out: &mut Vec<Block>) {
        for paragraph in paragraphs {
            if !self.budget.alive() {
                break;
            }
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
            self.block(out, Block::PageBreak);
        }
        let role = self.role(paragraph);
        let mut around = Around::default();
        let mut inlines = self.inlines(&paragraph.content, &mut around);
        lone_equation_is_display(&mut inlines);
        out.append(&mut around.before);
        if !inlines.is_empty() {
            self.block(out, Block::Paragraph(model::Paragraph { role, inlines }));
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
        let level = self.style_levels.get(paragraph.style).copied().flatten();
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
        let mut links = 0usize;
        let mut frames = vec![Frame {
            target: None,
            inlines: Vec::new(),
        }];
        for inline in content {
            let in_link = links > 0;
            match inline {
                source::Inline::Text { text, char_shape } => {
                    let style = self.style_of(*char_shape, in_link);
                    self.put(
                        &mut frames,
                        Inline::Text {
                            text: text.clone(),
                            style,
                        },
                    );
                }
                source::Inline::LineBreak => self.put(&mut frames, Inline::LineBreak),
                source::Inline::Tab => self.put(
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
                        let heap = target.as_ref().map_or(0, String::capacity);
                        if self.budget.node::<Frame>(heap) {
                            if target.is_some() {
                                links = links.saturating_add(1);
                            }
                            frames.push(Frame {
                                target,
                                inlines: Vec::new(),
                            });
                        }
                    }
                    Control::FieldEnd => self.close(&mut frames, &mut links),
                    other => {
                        let produced = self.control(other, around);
                        for inline in produced {
                            self.put(&mut frames, inline);
                        }
                    }
                },
            }
        }
        while frames.len() > 1 {
            self.close(&mut frames, &mut links);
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
                let inlines = crate::equation::equation_to_latex(script)
                    .map(|latex| Inline::Math {
                        latex,
                        display: false,
                    })
                    .into_iter()
                    .collect();
                self.paragraphs(&caption.paragraphs, false, &mut around.after);
                inlines
            }
            Control::Note { paragraphs, .. } => {
                let index = self.notes.len();
                if !self.budget.node::<model::Note>(0) {
                    return Vec::new();
                }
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
            Control::Ruby { base, reading } => {
                if reading.trim().is_empty() {
                    plain(base)
                } else if base.trim().is_empty() {
                    plain(reading)
                } else {
                    vec![Inline::Ruby {
                        base: base.clone(),
                        reading: reading.clone(),
                    }]
                }
            }
            Control::Overlap(characters) => plain(characters.trim()),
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

fn lone_equation_is_display(inlines: &mut [Inline]) {
    let mut visible = inlines.iter_mut().filter(|inline| match inline {
        Inline::Text { text, .. } => !text.trim().is_empty(),
        _ => true,
    });
    if let (Some(Inline::Math { display, .. }), None) = (visible.next(), visible.next()) {
        *display = true;
    }
}

fn plain(text: &str) -> Vec<Inline> {
    if text.is_empty() {
        return Vec::new();
    }
    vec![Inline::Text {
        text: text.to_string(),
        style: TextStyle::default(),
    }]
}

fn push(frames: &mut [Frame], inline: Inline) {
    if let Some(frame) = frames.last_mut() {
        frame.inlines.push(inline);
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

fn style_levels(document: &source::Document, budget: &mut Budget) -> Vec<Option<usize>> {
    let count = document.styles.len();
    if !budget.bytes(count.saturating_mul(size_of::<Option<usize>>())) {
        return Vec::new();
    }
    document
        .styles
        .iter()
        .map(|style| {
            crate::work::add(style.name.len().saturating_add(style.english_name.len()));
            outline_level(&style.name).or_else(|| outline_level(&style.english_name))
        })
        .collect()
}

fn link_targets(document: &source::Document, budget: &mut Budget) -> HashSet<String> {
    let mut targets = HashSet::new();
    for section in &document.sections {
        collect_targets(&section.paragraphs, &mut targets, budget);
    }
    targets
}

fn collect_targets(
    paragraphs: &[source::Paragraph],
    targets: &mut HashSet<String>,
    budget: &mut Budget,
) {
    for paragraph in paragraphs {
        for inline in &paragraph.content {
            let source::Inline::Control(control) = inline else {
                continue;
            };
            match &**control {
                Control::FieldBegin(field) => {
                    if let FieldKind::Hyperlink { target } = &field.kind
                        && target.starts_with('#')
                        && budget.node::<String>(target.capacity())
                    {
                        targets.insert(target.clone());
                    }
                }
                Control::Table(table) => {
                    for cell in &table.cells {
                        collect_targets(&cell.paragraphs, targets, budget);
                    }
                    collect_targets(&table.caption.paragraphs, targets, budget);
                }
                Control::Shape(shape) => collect_shape_targets(shape, targets, budget),
                Control::Note { paragraphs, .. } => collect_targets(paragraphs, targets, budget),
                Control::Equation { caption, .. } => {
                    collect_targets(&caption.paragraphs, targets, budget);
                }
                _ => {}
            }
        }
    }
}

fn collect_shape_targets(
    shape: &source::Shape,
    targets: &mut HashSet<String>,
    budget: &mut Budget,
) {
    collect_targets(&shape.paragraphs, targets, budget);
    collect_targets(&shape.caption.paragraphs, targets, budget);
    if let source::ShapeKind::Group(children) = &shape.kind {
        for child in children {
            collect_shape_targets(child, targets, budget);
        }
    }
}

#[cfg(test)]
#[path = "convert.test.rs"]
mod tests;

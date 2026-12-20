mod charts;
mod circled;
mod columns;
mod flow;
mod links;
mod numbers;
mod overlap;
mod shapes;
mod symbols;
mod tables;
mod toc;

use std::collections::HashMap;

use crate::budget::Budget;
use crate::budget::MAP_ENTRY;
use crate::convert::columns::Columns;
use crate::covering::Covering;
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
use crate::source::SymbolFont;

const MAX_HEADING_LEVEL: u8 = 6;
const MAX_STYLE_HEADING_LINES: usize = 2;

/// Turns the source model of a document into its Markdown model, charging every node it builds
/// to `budget`.
pub(crate) fn convert(
    document: &source::Document,
    budget: &mut Budget,
) -> Result<model::Document, Error> {
    let links = links::Links::build(document, budget);
    let style_levels = levels_by_style(document, budget, outline_level);
    let toc_levels = levels_by_style(document, budget, toc::level);
    let (memos, memo_sections) = memos_by_number(document, budget);
    let mut converter = Converter {
        source: document,
        budget,
        notes: Vec::new(),
        comments: Vec::new(),
        memos,
        memo_sections,
        section: 0,
        running: Vec::new(),
        in_body: false,
        in_running: false,
        numbered: false,
        links,
        style_levels,
        toc_levels,
        counters: HashMap::new(),
        outline: None,
        in_note: false,
        columns: Columns::default(),
    };
    let mut blocks = Vec::new();
    for (index, section) in document.sections.iter().enumerate() {
        converter.outline = section.outline_numbering;
        converter.section = index;
        converter.columns = Columns::default();
        if index > 0 {
            converter.block(&mut blocks, Block::PageBreak);
        }
        converter.master_pages(section, &mut blocks);
        converter.paragraphs(&section.paragraphs, true, &mut blocks);
    }
    let notes = converter.notes;
    let comments = converter.comments;
    let running = converter.running;
    budget.check()?;
    Ok(model::Document {
        blocks,
        notes,
        comments,
        running,
    })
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
    comments: Vec<model::Note>,
    memos: HashMap<(usize, u32), Memo>,
    memo_sections: HashMap<u32, usize>,
    section: usize,
    running: Vec<model::Running>,
    in_body: bool,
    in_running: bool,
    numbered: bool,
    links: links::Links,
    style_levels: Vec<Option<usize>>,
    toc_levels: Vec<Option<u8>>,
    counters: HashMap<CounterKey, Counter>,
    outline: Option<usize>,
    in_note: bool,
    columns: Columns,
}

#[derive(Debug, Default)]
struct Around {
    before: Vec<Block>,
    after: Vec<Block>,
    line: Option<(i32, i32)>,
}

struct NestingLevel {
    target: Option<String>,
    guide: Option<String>,
    comment: Option<usize>,
    inlines: Vec<Inline>,
}

enum Memo {
    Unread(usize),
    Comment(Option<usize>),
}

fn memos_by_number(
    document: &source::Document,
    budget: &mut Budget,
) -> (HashMap<(usize, u32), Memo>, HashMap<u32, usize>) {
    let mut memos = HashMap::new();
    let mut sections = HashMap::new();
    for (index, memo) in document.memos.iter().enumerate() {
        if !budget.bytes(MAP_ENTRY.saturating_mul(2)) {
            break;
        }
        memos
            .entry((memo.section, memo.number))
            .or_insert(Memo::Unread(index));
        sections.entry(memo.number).or_insert(memo.section);
    }
    (memos, sections)
}

impl Converter<'_> {
    fn block(&mut self, out: &mut Vec<Block>, block: Block) {
        let heap = block.heap();
        if self.budget.node::<Block>(heap) {
            out.push(block);
        }
    }

    fn lift(&mut self, inlines: Vec<Inline>, out: &mut Vec<Block>) {
        let mut kept = Vec::with_capacity(inlines.len());
        for inline in inlines {
            if self.budget.node::<Inline>(inline.heap()) {
                kept.push(inline);
            }
        }
        if !kept.is_empty() {
            self.block(
                out,
                Block::Paragraph(model::Paragraph {
                    role: Role::Body,
                    inlines: kept,
                }),
            );
        }
    }

    fn put(&mut self, frames: &mut [NestingLevel], inline: Inline) {
        let heap = inline.heap();
        if self.budget.node::<Inline>(heap) {
            push(frames, inline);
        }
    }

    fn close(&mut self, frames: &mut Vec<NestingLevel>, links: &mut usize) {
        if frames.len() < 2 {
            return;
        }
        let Some(frame) = frames.pop() else {
            return;
        };
        let comment = frame.comment;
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
            None if frame
                .guide
                .as_deref()
                .is_some_and(|guide| shows_only(&frame.inlines, guide)) => {}
            None => {
                for inline in frame.inlines {
                    push(frames, inline);
                }
            }
        }
        if let Some(index) = comment {
            self.put(frames, Inline::CommentRef(index));
        }
    }

    fn comment(&mut self, author: &str, paragraphs: &[source::Paragraph]) -> Option<usize> {
        if !self.budget.node::<model::Note>(0) {
            return None;
        }
        let index = self.comments.len();
        self.comments.push(model::Note { blocks: Vec::new() });
        let outer = std::mem::replace(&mut self.in_note, true);
        let mut blocks = Vec::new();
        self.paragraphs(paragraphs, false, &mut blocks);
        self.in_note = outer;
        if blocks.is_empty() {
            self.comments.truncate(index);
            return None;
        }
        let author = author.trim();
        if !author.is_empty() {
            let name = Inline::Text {
                text: readable(author),
                style: TextStyle {
                    bold: true,
                    ..TextStyle::default()
                },
            };
            if self.budget.node::<Inline>(name.heap()) && self.budget.node::<Inline>(1) {
                match blocks.first_mut() {
                    Some(Block::Paragraph(paragraph)) if paragraph.role == Role::Body => {
                        paragraph.inlines.splice(0..0, [name, space()]);
                    }
                    _ => self.block_at_start(&mut blocks, name),
                }
            }
        }
        if let Some(comment) = self.comments.get_mut(index) {
            comment.blocks = blocks;
        }
        Some(index)
    }

    fn block_at_start(&mut self, blocks: &mut Vec<Block>, inline: Inline) {
        let block = Block::Paragraph(model::Paragraph {
            role: Role::Body,
            inlines: vec![inline],
        });
        if self.budget.node::<Block>(block.heap()) {
            blocks.insert(0, block);
        }
    }

    fn memo_comment(
        &mut self,
        author: &str,
        number: Option<u32>,
        paragraphs: &[source::Paragraph],
    ) -> Option<usize> {
        let key = number.map(|number| {
            let here = (self.section, number);
            match self.memo_sections.get(&number) {
                Some(section) if !self.memos.contains_key(&here) => (*section, number),
                _ => here,
            }
        });
        let known = key.and_then(|key| self.memos.get(&key));
        if !paragraphs.is_empty() {
            if let Some(Memo::Comment(index)) = known {
                return *index;
            }
            let index = self.comment(author, paragraphs);
            if let Some(key) = key
                && self.budget.bytes(MAP_ENTRY)
            {
                self.memos.insert(key, Memo::Comment(index));
            }
            return index;
        }
        let key = key?;
        match self.memos.get(&key)? {
            Memo::Comment(index) => *index,
            Memo::Unread(at) => {
                let at = *at;
                self.memos.insert(key, Memo::Comment(None));
                let source = self.source;
                let index = source
                    .memos
                    .get(at)
                    .and_then(|memo| self.comment(author, &memo.paragraphs));
                self.memos.insert(key, Memo::Comment(index));
                index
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
        let outer = std::mem::replace(&mut self.in_body, top && !self.in_running);
        self.paragraph_in(paragraph, top, out);
        self.in_body = outer;
    }

    fn paragraph_in(&mut self, paragraph: &source::Paragraph, top: bool, out: &mut Vec<Block>) {
        let shape = self.source.para_shapes.get(paragraph.para_shape);
        if top {
            let starts_page = if paragraph.page_break || shape.is_some_and(|s| s.page_break_before)
            {
                self.columns.page();
                true
            } else {
                paragraph
                    .first_line
                    .is_some_and(|start| self.columns.starts_page(start))
            };
            if let Some(count) = paragraph.columns {
                self.columns.area(count);
            }
            if starts_page {
                self.block(out, Block::PageBreak);
            }
        }
        let role = self.role(paragraph);
        let entry = matches!(role, Role::ListItem { .. }) && self.toc_level(paragraph).is_some();
        let body_top = self
            .source
            .sections
            .get(self.section)
            .map_or(0, |section| section.body.top);
        let mut around = Around {
            line: paragraph
                .top
                .filter(|_| self.in_body && paragraph.later_lines.is_empty())
                .map(|top| (top, body_top)),
            ..Around::default()
        };
        let mut inlines = self.inlines(&paragraph.content, &mut around);
        let anchor = links::paragraph_anchor(paragraph.id);
        if paragraph.id != 0
            && !self.in_running
            && self.links.wants(&anchor)
            && self.budget.node::<Inline>(anchor.capacity())
            && self.links.place(&anchor, self.budget)
        {
            inlines.insert(0, Inline::Anchor(anchor));
        }
        lone_equation_is_display(&mut inlines);
        if entry {
            toc::drop_page_number(&mut inlines);
        }
        if entry {
            Covering::of(&inlines).strip_all(&mut inlines);
        }
        out.append(&mut around.before);
        if !inlines.is_empty() {
            self.block(out, Block::Paragraph(model::Paragraph { role, inlines }));
        }
        out.append(&mut around.after);
        if top && self.in_body && paragraph.later_lines.is_empty() {
            for _ in 0..self.table_pages(paragraph) {
                crate::work::add(1);
                if !self.budget.node::<Block>(0) {
                    break;
                }
                out.push(Block::PageWithin);
            }
        }
        if top {
            for start in &paragraph.later_lines {
                if self.columns.starts_page(*start) {
                    self.block(out, Block::PageWithin);
                }
            }
        }
    }

    fn table_pages(&self, paragraph: &source::Paragraph) -> u32 {
        let (Some(start), true) = (paragraph.top, self.columns.single()) else {
            return 0;
        };
        let height = self
            .source
            .sections
            .get(self.section)
            .map_or(0, |section| section.body.height);
        let mut at = start;
        let mut pages = 0u32;
        for inline in &paragraph.content {
            if let source::Inline::Control(control) = inline
                && let Control::Table(table) = &**control
                && !table.in_line
                && table
                    .float
                    .is_none_or(|float| float.from == source::FloatEdge::Paragraph)
            {
                let flow = flow::table(table, at, height);
                pages = pages.saturating_add(flow.pages);
                at = flow.end;
            }
        }
        pages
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

    fn toc_level(&self, paragraph: &source::Paragraph) -> Option<u8> {
        self.toc_levels.get(paragraph.style).copied().flatten()
    }

    fn style_role(&self, paragraph: &source::Paragraph) -> Role {
        if let Some(level) = self.toc_level(paragraph) {
            return Role::ListItem {
                depth: level.saturating_sub(1),
                marker: Marker::Bullet,
            };
        }
        let level = self
            .style_levels
            .get(paragraph.style)
            .copied()
            .flatten()
            .filter(|_| paragraph.lines <= MAX_STYLE_HEADING_LINES);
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
        Some(readable(&text))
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
        let mut frames = vec![NestingLevel {
            target: None,
            guide: None,
            comment: None,
            inlines: Vec::new(),
        }];
        let mut box_end = None;
        let first_text = content.iter().position(is_text);
        let last_text = content.iter().rposition(is_text);
        for (at, inline) in content.iter().enumerate() {
            let in_link = links > 0;
            if let source::Inline::Text { text, .. } = inline
                && joins(box_end.take(), text.chars().next())
            {
                self.put(&mut frames, space());
            }
            box_end = None;
            match inline {
                source::Inline::Text { text, char_shape } => {
                    let style = self.style_of(*char_shape, in_link);
                    let font = self
                        .source
                        .char_shapes
                        .get(*char_shape)
                        .map(|shape| shape.symbol_font)
                        .unwrap_or_default();
                    self.put(
                        &mut frames,
                        Inline::Text {
                            text: symbols::readable(text, font).into_owned(),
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
                            FieldKind::Hyperlink { target } => self.links.resolve(target),
                            FieldKind::Bookmark { name } => {
                                if !self.in_running && self.links.place(name.trim(), self.budget) {
                                    self.put(&mut frames, Inline::Anchor(name.trim().to_string()));
                                }
                                None
                            }
                            FieldKind::ClickHere { .. }
                            | FieldKind::Memo { .. }
                            | FieldKind::Other(_) => None,
                        };
                        let guide = match &field.kind {
                            FieldKind::ClickHere { guide } => guide.clone(),
                            _ => None,
                        };
                        let heap = target
                            .as_ref()
                            .map_or(0, String::capacity)
                            .saturating_add(guide.as_ref().map_or(0, String::capacity));
                        let comment = match &field.kind {
                            FieldKind::Memo {
                                author,
                                number,
                                paragraphs,
                            } => self.memo_comment(author, *number, paragraphs),
                            _ => None,
                        };
                        if self.budget.node::<NestingLevel>(heap) {
                            if target.is_some() {
                                links = links.saturating_add(1);
                            }
                            frames.push(NestingLevel {
                                target,
                                guide,
                                comment,
                                inlines: Vec::new(),
                            });
                        }
                    }
                    Control::FieldEnd => self.close(&mut frames, &mut links),
                    Control::Table(_) | Control::Shape(_) => {
                        let in_text = !in_link
                            && first_text.is_some_and(|first| first < at)
                            && last_text.is_some_and(|last| at < last);
                        let float = match &**control {
                            Control::Table(table) => table.float,
                            Control::Shape(shape) => shape.float,
                            _ => None,
                        };
                        let placed = around.after.len();
                        let produced = match &**control {
                            Control::Table(table) => self.table(table, in_text, &mut around.after),
                            Control::Shape(shape) => self.shape(shape, in_text, around),
                            _ => Vec::new(),
                        };
                        if frames.len() == 1
                            && let (Some(float), Some((line, body_top))) = (float, around.line)
                            && float.above(line, body_top)
                        {
                            let mut above = around.after.split_off(placed.min(around.after.len()));
                            self.lift(produced, &mut around.before);
                            around.before.append(&mut above);
                            continue;
                        }
                        let before = frames.last().and_then(|frame| last_char(&frame.inlines));
                        if joins(before, first_char(&produced)) {
                            self.put(&mut frames, space());
                        }
                        box_end = last_char(&produced);
                        for inline in produced {
                            self.put(&mut frames, inline);
                        }
                    }
                    other => {
                        for inline in self.control(other, around) {
                            self.put(&mut frames, inline);
                        }
                    }
                },
            }
        }
        while frames.len() > 1 {
            self.close(&mut frames, &mut links);
        }
        let mut inlines = frames.pop().map(|frame| frame.inlines).unwrap_or_default();
        inlines.shrink_to_fit();
        inlines
    }

    fn running(&mut self, paragraphs: &[source::Paragraph]) -> Option<usize> {
        let outer = (self.in_running, self.numbered);
        self.in_running = true;
        self.numbered = false;
        let mut blocks = Vec::new();
        self.paragraphs(paragraphs, false, &mut blocks);
        let numbered = self.numbered;
        (self.in_running, self.numbered) = outer;
        if !self.budget.node::<model::Running>(0) {
            return None;
        }
        self.running.push(model::Running { blocks, numbered });
        Some(self.running.len() - 1)
    }

    fn master_pages(&mut self, section: &source::Section, out: &mut Vec<Block>) {
        let mut shown = model::MasterPages::default();
        for master in section
            .master_pages
            .iter()
            .filter_map(|index| self.source.master_pages.get(*index))
        {
            let Some(index) = self.running(&master.paragraphs) else {
                continue;
            };
            match master.pages {
                source::MasterPages::Both => {
                    shown.even = Some(index);
                    shown.odd = Some(index);
                }
                source::MasterPages::Even => shown.even = Some(index),
                source::MasterPages::Odd => shown.odd = Some(index),
                source::MasterPages::Last => shown.last = Some(index),
                source::MasterPages::Page(page) => {
                    if self.budget.bytes(size_of::<(u32, usize)>()) {
                        shown.numbered.push((page, index));
                    }
                }
            }
        }
        shown.numbered.sort_by_key(|(page, _)| *page);
        shown.numbered.dedup_by_key(|(page, _)| *page);
        self.block(out, Block::MasterPages(shown));
    }

    fn running_text(
        &mut self,
        kind: source::HeaderFooterKind,
        pages: source::PageSet,
        paragraphs: &[source::Paragraph],
        around: &mut Around,
    ) {
        let Some(index) = self.running(paragraphs) else {
            return;
        };
        let block = Block::Running {
            kind: match kind {
                source::HeaderFooterKind::Header => model::RunningKind::Header,
                source::HeaderFooterKind::Footer => model::RunningKind::Footer,
            },
            pages: match pages {
                source::PageSet::Both => model::Pages::Both,
                source::PageSet::Even => model::Pages::Even,
                source::PageSet::Odd => model::Pages::Odd,
            },
            index,
        };
        self.block(&mut around.before, block);
    }

    fn control(&mut self, control: &Control, around: &mut Around) -> Vec<Inline> {
        match control {
            Control::Table(table) => {
                self.table(table, false, &mut around.after);
                Vec::new()
            }
            Control::Shape(shape) => self.shape(shape, false, around),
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
            Control::Note {
                mark, paragraphs, ..
            } => {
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
                let mut inlines = plain(&mark.prefix);
                inlines.push(Inline::NoteRef(index));
                inlines.extend(plain(&mark.suffix));
                inlines
            }
            Control::Ruby { base, reading } => {
                if reading.trim().is_empty() {
                    plain(base)
                } else if base.trim().is_empty() {
                    plain(reading)
                } else {
                    vec![Inline::Ruby {
                        base: readable(base),
                        reading: readable(reading),
                    }]
                }
            }
            Control::Overlap { text, frame } => plain(&overlap::written(text, *frame)),
            Control::Bookmark(name)
                if !self.in_running && self.links.place(name.trim(), self.budget) =>
            {
                vec![Inline::Anchor(name.trim().to_string())]
            }
            Control::AutoNumber {
                kind: AutoNumberKind::Page,
                ..
            } if self.in_running => {
                self.numbered = true;
                vec![Inline::PageNumber]
            }
            Control::AutoNumber {
                kind,
                number,
                char_shape,
            } => {
                if matches!(
                    kind,
                    AutoNumberKind::Figure
                        | AutoNumberKind::Table
                        | AutoNumberKind::Equation
                        | AutoNumberKind::Other
                ) {
                    vec![Inline::Text {
                        text: number.to_string(),
                        style: self.style_of(*char_shape, false),
                    }]
                } else {
                    Vec::new()
                }
            }
            Control::HeaderFooter {
                kind,
                pages,
                paragraphs,
            } => {
                if self.in_body {
                    self.running_text(*kind, *pages, paragraphs, around);
                }
                Vec::new()
            }
            Control::HidePage {
                header,
                footer,
                master_page,
            } => {
                if self.in_body {
                    self.block(
                        &mut around.before,
                        Block::Hide {
                            header: *header,
                            footer: *footer,
                            master_page: *master_page,
                        },
                    );
                }
                Vec::new()
            }
            Control::Form { checked, text } => {
                let shown = match checked {
                    Some(true) => format!("\u{2612} {text}"),
                    Some(false) => format!("\u{2610} {text}"),
                    None => text.clone(),
                };
                plain(shown.trim())
            }
            Control::Hidden { paragraphs } => self
                .comment("", paragraphs)
                .map(Inline::CommentRef)
                .into_iter()
                .collect(),
            Control::Bookmark(_) | Control::FieldBegin(_) | Control::FieldEnd => Vec::new(),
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

fn readable(text: &str) -> String {
    symbols::readable(text, SymbolFont::default()).into_owned()
}

fn space() -> Inline {
    Inline::Text {
        text: " ".to_string(),
        style: TextStyle::default(),
    }
}

fn first_char(inlines: &[Inline]) -> Option<char> {
    match inlines.first() {
        Some(Inline::Text { text, .. }) => text.chars().next(),
        _ => None,
    }
}

fn last_char(inlines: &[Inline]) -> Option<char> {
    match inlines.last() {
        Some(Inline::Text { text, .. }) => text.chars().next_back(),
        _ => None,
    }
}

fn joins(before: Option<char>, after: Option<char>) -> bool {
    before.is_some_and(|c| c.is_ascii_alphanumeric())
        && after.is_some_and(|c| c.is_ascii_alphanumeric())
}

fn is_text(inline: &source::Inline) -> bool {
    matches!(inline, source::Inline::Text { text, .. } if !text.trim().is_empty())
}

fn plain(text: &str) -> Vec<Inline> {
    if text.is_empty() {
        return Vec::new();
    }
    vec![Inline::Text {
        text: readable(text),
        style: TextStyle::default(),
    }]
}

fn push(frames: &mut [NestingLevel], inline: Inline) {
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

fn levels_by_style<T>(
    document: &source::Document,
    budget: &mut Budget,
    level: fn(&str) -> Option<T>,
) -> Vec<Option<T>> {
    let count = document.styles.len();
    if !budget.bytes(count.saturating_mul(size_of::<Option<T>>())) {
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

fn shows_only(inlines: &[Inline], guide: &str) -> bool {
    let mut text = String::new();
    for inline in inlines {
        match inline {
            Inline::Text { text: piece, .. } => text.push_str(piece),
            _ => return false,
        }
    }
    let guide = guide.trim();
    !guide.is_empty() && text.trim() == guide
}

#[cfg(test)]
#[path = "convert.test.rs"]
mod tests;

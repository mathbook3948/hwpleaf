use std::collections::HashMap;

use crate::budget::Budget;
use crate::hwpx::head::Refs;
use crate::hwpx::switch::OOXML_CHART;
use crate::hwpx::switch::expanded_with;
use crate::limits::MAX_DEPTH;
use crate::source::AutoNumberKind;
use crate::source::Caption;
use crate::source::CaptionSide;
use crate::source::Cell;
use crate::source::Control;
use crate::source::Extent;
use crate::source::Field;
use crate::source::FieldKind;
use crate::source::Float;
use crate::source::FloatEdge;
use crate::source::Frame;
use crate::source::HeaderFooterKind;
use crate::source::Inline;
use crate::source::LinePositions;
use crate::source::MasterPage;
use crate::source::MasterPages;
use crate::source::NoteKind;
use crate::source::NoteMark;
use crate::source::NoteMarks;
use crate::source::PageBody;
use crate::source::PageSet;
use crate::source::Paragraph;
use crate::source::Section;
use crate::source::Shape;
use crate::source::ShapeKind;
use crate::source::Table;
use crate::source::TableSplit;
use crate::xml::Child;
use crate::xml::Element;
use crate::xml::Ns;
use crate::xml::Tree;

const SHAPES: [&str; 11] = [
    "rect",
    "ellipse",
    "arc",
    "polygon",
    "curve",
    "line",
    "connectLine",
    "textart",
    "ole",
    "video",
    "chart",
];

/// Reads one `Contents/sectionN.xml` into a section, charging every node it builds to `budget`,
/// with the ids of the master pages its section properties name, which the section's
/// `master_pages` does not hold yet.
pub(crate) fn read_section(
    tree: &Tree,
    refs: &Refs,
    bins: &HashMap<String, usize>,
    charts: &HashMap<String, usize>,
    max_depth: usize,
    budget: &mut Budget,
) -> (Section, Vec<String>) {
    let mut reader = Reader::new(refs, bins, charts, max_depth, budget);
    let paragraphs = tree
        .root()
        .map(|root| reader.paragraphs(root, 0))
        .unwrap_or_default();
    let section = Section {
        paragraphs,
        outline_numbering: reader.outline,
        page_start: reader.page_start,
        master_pages: Vec::new(),
        body: reader.body,
    };
    (section, reader.master_refs)
}

/// Reads one `Contents/masterpageN.xml` into a master page, or `None` when it is no master page
/// or applies to a page this reader does not place, such as one chosen by its number.
pub(crate) fn read_master_page(
    tree: &Tree,
    refs: &Refs,
    bins: &HashMap<String, usize>,
    charts: &HashMap<String, usize>,
    max_depth: usize,
    budget: &mut Budget,
) -> Option<MasterPage> {
    let root = tree.root().filter(|root| root.name() == "masterPage")?;
    let pages = match root.attribute("type")? {
        "BOTH" => MasterPages::Both,
        "EVEN" => MasterPages::Even,
        "ODD" => MasterPages::Odd,
        "LAST_PAGE" => MasterPages::Last,
        "OPTIONAL_PAGE" => MasterPages::Page(root.number("pageNumber").filter(|page| *page > 0)?),
        _ => return None,
    };
    let mut reader = Reader::new(refs, bins, charts, max_depth, budget);
    let paragraphs = reader.list(root, 0);
    reader
        .budget
        .node::<MasterPage>(0)
        .then_some(MasterPage { pages, paragraphs })
}

struct Reader<'a> {
    refs: &'a Refs,
    bins: &'a HashMap<String, usize>,
    charts: &'a HashMap<String, usize>,
    budget: &'a mut Budget,
    max_depth: usize,
    outline: Option<usize>,
    page_start: Option<u32>,
    body: PageBody,
    deletions: Deletions,
    master_refs: Vec<String>,
    lines: LinePositions,
    columns: Option<u32>,
    note_marks: NoteMarks,
}

#[derive(Default)]
struct Deletions {
    marks: HashMap<String, Marks>,
    depth: usize,
}

#[derive(Default)]
struct Marks {
    closed_later: usize,
    open: usize,
}

impl Deletions {
    fn begin(&mut self, id: &str) {
        if let Some(marks) = self
            .marks
            .get_mut(id)
            .filter(|marks| marks.closed_later > 0)
        {
            marks.closed_later -= 1;
            marks.open += 1;
            self.depth += 1;
        }
    }

    fn end(&mut self, id: &str) {
        if let Some(marks) = self.marks.get_mut(id).filter(|marks| marks.open > 0) {
            marks.open -= 1;
            self.depth -= 1;
        }
    }

    fn active(&self) -> bool {
        self.depth > 0
    }
}

#[derive(Default)]
struct Content {
    out: Vec<Inline>,
    buffer: String,
    shape: usize,
}

impl<'a> Reader<'a> {
    fn new(
        refs: &'a Refs,
        bins: &'a HashMap<String, usize>,
        charts: &'a HashMap<String, usize>,
        max_depth: usize,
        budget: &'a mut Budget,
    ) -> Self {
        Self {
            refs,
            bins,
            charts,
            budget,
            max_depth: max_depth.min(MAX_DEPTH),
            outline: None,
            page_start: None,
            body: PageBody::default(),
            deletions: Deletions::default(),
            master_refs: Vec::new(),
            lines: LinePositions::default(),
            columns: None,
            note_marks: NoteMarks::default(),
        }
    }

    fn deletion_marks(&mut self, list: Element<'_>) -> HashMap<String, Marks> {
        let mut found: HashMap<&str, Marks> = HashMap::new();
        let texts = self
            .expand(list)
            .into_iter()
            .filter(|element| element.is(Ns::Paragraph, "p"))
            .flat_map(|paragraph| self.expand(paragraph))
            .filter(|element| element.is(Ns::Paragraph, "run"))
            .flat_map(|run| self.expand(run))
            .filter(|element| element.is(Ns::Paragraph, "t"));
        for text in texts {
            for mark in text.elements() {
                crate::work::add(1);
                let id = mark.attribute("Id").unwrap_or_default();
                if mark.is(Ns::Paragraph, "deleteBegin") {
                    found.entry(id).or_default().open += 1;
                } else if mark.is(Ns::Paragraph, "deleteEnd")
                    && let Some(marks) = found.get_mut(id).filter(|marks| marks.open > 0)
                {
                    marks.open -= 1;
                    marks.closed_later += 1;
                }
            }
        }
        found
            .into_iter()
            .filter(|(_, marks)| marks.closed_later > 0)
            .filter(|(id, _)| self.budget.node::<(String, Marks)>(id.len()))
            .map(|(id, marks)| {
                let closed_later = marks.closed_later;
                (
                    id.to_string(),
                    Marks {
                        closed_later,
                        open: 0,
                    },
                )
            })
            .collect()
    }

    fn text(&mut self, content: &mut Content, text: &str, shape: usize) {
        if text.is_empty() {
            return;
        }
        if !content.buffer.is_empty() && content.shape != shape {
            self.flush(content);
        }
        content.shape = shape;
        content.buffer.push_str(text);
    }

    fn flush(&mut self, content: &mut Content) {
        if content.buffer.is_empty() {
            return;
        }
        let text = std::mem::take(&mut content.buffer);
        let inline = Inline::Text {
            text,
            char_shape: content.shape,
        };
        self.place(&mut content.out, inline);
    }

    fn push(&mut self, content: &mut Content, inline: Inline) {
        self.flush(content);
        self.place(&mut content.out, inline);
    }

    fn place(&mut self, out: &mut Vec<Inline>, inline: Inline) {
        if self.budget.node::<Inline>(inline.heap()) {
            out.push(inline);
        }
    }

    fn paragraph(&mut self, element: Element<'_>, depth: usize) -> Paragraph {
        crate::work::add(1);
        let mut paragraph = Paragraph {
            para_shape: self.refs.para_shape(element.number("paraPrIDRef")),
            style: self.refs.style(element.number("styleIDRef")),
            id: element.number("id").unwrap_or(0),
            page_break: element.attribute("pageBreak") == Some("1"),
            column_break: element.attribute("columnBreak") == Some("1"),
            ..Paragraph::default()
        };
        if !self.budget.node::<Paragraph>(0) {
            return paragraph;
        }
        let mut content = Content::default();
        for child in self.expand(element) {
            if !self.budget.alive() {
                break;
            }
            if child.is(Ns::Paragraph, "run") {
                self.run(child, depth, &mut content);
            } else if child.is(Ns::Paragraph, "linesegarray") {
                let segments = || {
                    child
                        .elements()
                        .filter(|segment| segment.is(Ns::Paragraph, "lineseg"))
                };
                paragraph.extent = Extent::read(
                    segments().map(|segment| {
                        crate::work::add(1);
                        let at = |name: &str| {
                            segment
                                .attribute(name)
                                .and_then(|text| text.trim().parse().ok())
                                .unwrap_or(0)
                        };
                        (at("vertpos"), at("vertsize"))
                    }),
                    self.budget,
                );
                if depth == 0 {
                    let lines = segments().map(|segment| {
                        let vertical = segment
                            .attribute("vertpos")
                            .and_then(|text| text.trim().parse().ok());
                        (vertical, segment.number("flags").unwrap_or(0))
                    });
                    self.lines.lay_out(&mut paragraph, lines, self.budget);
                }
            }
        }
        self.flush(&mut content);
        paragraph.content = content.out;
        paragraph.content.shrink_to_fit();
        if depth == 0 {
            paragraph.columns = self.columns.take();
        }
        paragraph
    }

    fn expand<'t>(&self, parent: Element<'t>) -> Vec<Element<'t>> {
        expanded_with(parent, &|uri, case| {
            uri == OOXML_CHART && self.charts_read(case)
        })
    }

    fn charts_read(&self, case: Element<'_>) -> bool {
        let mut charts = case
            .elements()
            .filter(|element| element.is(Ns::Paragraph, "chart"))
            .peekable();
        charts.peek().is_some()
            && charts.all(|chart| {
                chart
                    .attribute("chartIDRef")
                    .is_some_and(|path| self.charts.contains_key(&crate::zip::key(path)))
            })
    }

    fn run(&mut self, run: Element<'_>, depth: usize, content: &mut Content) {
        let shape = self.refs.char_shape(run.number("charPrIDRef"));
        for child in self.expand(run) {
            if !self.budget.alive() {
                break;
            }
            crate::work::add(1);
            match child.name() {
                "t" if child.ns() == Ns::Paragraph => self.characters(child, shape, content),
                _ if self.deletions.active() && child.name() != "secPr" => {}
                "ctrl" if child.ns() == Ns::Paragraph => {
                    for control in self.expand(child) {
                        if let Some(mut made) = self.control(control, depth) {
                            made.placed_in(shape);
                            self.push(content, Inline::Control(Box::new(made)));
                        }
                    }
                }
                _ => {
                    if let Some(mut made) = self.control(child, depth) {
                        made.placed_in(shape);
                        self.push(content, Inline::Control(Box::new(made)));
                    }
                }
            }
        }
    }

    fn characters(&mut self, element: Element<'_>, shape: usize, content: &mut Content) {
        for child in element.children() {
            match child {
                Child::Element(inner) if inner.is(Ns::Paragraph, "deleteBegin") => {
                    self.deletions
                        .begin(inner.attribute("Id").unwrap_or_default());
                }
                Child::Element(inner) if inner.is(Ns::Paragraph, "deleteEnd") => {
                    self.deletions
                        .end(inner.attribute("Id").unwrap_or_default());
                }
                _ if self.deletions.active() => {}
                Child::Text(text) => self.text(content, text, shape),
                Child::Element(inner) if inner.ns() == Ns::Paragraph => match inner.name() {
                    "lineBreak" => self.push(content, Inline::LineBreak),
                    "tab" => self.push(content, Inline::Tab),
                    "nbSpace" | "fwSpace" => self.text(content, " ", shape),
                    "hyphen" | "hypen" => self.text(content, "-", shape),
                    _ => {}
                },
                Child::Element(_) => {}
            }
        }
    }

    fn control(&mut self, element: Element<'_>, depth: usize) -> Option<Control> {
        if element.ns() != Ns::Paragraph {
            return None;
        }
        let name = element.name();
        if name == "secPr" {
            self.section_properties(element);
            return None;
        }
        if name == "colPr" {
            if depth == 0 {
                self.columns = Some(
                    element
                        .number("colCount")
                        .unwrap_or(1)
                        .clamp(1, crate::source::MAX_COLUMNS),
                );
            }
            return None;
        }
        if depth >= self.max_depth {
            return None;
        }
        match name {
            "tbl" => Some(Control::Table(self.table(element, depth))),
            "pic" | "container" => Some(Control::Shape(self.shape(element, depth))),
            "equation" => Some(self.equation(element, depth)),
            _ if SHAPES.contains(&name) => Some(Control::Shape(self.shape(element, depth))),
            "footNote" | "endNote" => {
                let kind = if name == "footNote" {
                    NoteKind::Footnote
                } else {
                    NoteKind::Endnote
                };
                Some(Control::Note {
                    kind,
                    mark: self.note_marks.of(kind),
                    paragraphs: self.list(element, depth),
                })
            }
            "header" | "footer" => Some(Control::HeaderFooter {
                kind: if name == "header" {
                    HeaderFooterKind::Header
                } else {
                    HeaderFooterKind::Footer
                },
                pages: match element.attribute("applyPageType") {
                    Some("EVEN") => PageSet::Even,
                    Some("ODD") => PageSet::Odd,
                    _ => PageSet::Both,
                },
                paragraphs: self.list(element, depth),
            }),
            "pageHiding" => Some(Control::HidePage {
                header: element.attribute("hideHeader") == Some("1"),
                footer: element.attribute("hideFooter") == Some("1"),
                master_page: element.attribute("hideMasterPage") == Some("1"),
            }),
            "hiddenComment" => Some(Control::Hidden {
                paragraphs: self.list(element, depth),
            }),
            "bookmark" => Some(Control::Bookmark(
                element.attribute("name").unwrap_or_default().to_string(),
            )),
            "autoNum" => Some(Control::AutoNumber {
                kind: match element.attribute("numType") {
                    Some("PAGE") => AutoNumberKind::Page,
                    Some("FOOTNOTE") => AutoNumberKind::Footnote,
                    Some("ENDNOTE") => AutoNumberKind::Endnote,
                    Some("PICTURE") => AutoNumberKind::Figure,
                    Some("TABLE") => AutoNumberKind::Table,
                    Some("EQUATION") => AutoNumberKind::Equation,
                    _ => AutoNumberKind::Other,
                },
                number: element.number("num").unwrap_or(0),
                char_shape: crate::source::NO_CHAR_SHAPE,
            }),
            "dutmal" => Some(Control::Ruby {
                base: part(element, "mainText"),
                reading: part(element, "subText"),
            }),
            "compose" => Some(Control::Overlap {
                text: element
                    .attribute("composeText")
                    .unwrap_or_default()
                    .to_string(),
                frame: match element.attribute("circleType") {
                    Some("CHAR") | None => Frame::None,
                    Some("SHAPE_CIRCLE") => Frame::Circle,
                    Some("SHAPE_REVERSAL_CIRCLE") => Frame::ReversedCircle,
                    Some("SHAPE_RECTANGLE") => Frame::Square,
                    Some("SHAPE_REVERSAL_RECTANGLE") => Frame::ReversedSquare,
                    Some(_) => Frame::Other,
                },
            }),
            "btn" => Some(Control::Form {
                checked: None,
                text: caption_of(element),
            }),
            "checkBtn" | "radioBtn" => Some(Control::Form {
                checked: Some(element.attribute("value") == Some("CHECKED")),
                text: caption_of(element),
            }),
            "edit" => Some(Control::Form {
                checked: None,
                text: part(element, "text").trim().to_string(),
            }),
            "comboBox" => Some(Control::Form {
                checked: None,
                text: element
                    .attribute("selectedValue")
                    .unwrap_or_default()
                    .trim()
                    .to_string(),
            }),
            "fieldBegin" => Some(Control::FieldBegin(self.field(element, depth))),
            "fieldEnd" => Some(Control::FieldEnd),
            _ => None,
        }
    }

    fn section_properties(&mut self, element: Element<'_>) {
        if let Some(body) = page_body(element) {
            self.body = body;
        }
        self.outline = self.refs.numbering(element.number("outlineShapeIDRef"));
        if let Some(start) = element.child(Ns::Paragraph, "startNum") {
            self.page_start = start.number("page").filter(|page| *page > 0);
        }
        if let Some(mark) = note_mark(element, "footNotePr") {
            self.note_marks.footnote = mark;
        }
        if let Some(mark) = note_mark(element, "endNotePr") {
            self.note_marks.endnote = mark;
        }
        for master in element.elements() {
            crate::work::add(1);
            if master.is(Ns::Paragraph, "masterPage")
                && let Some(id) = master.attribute("idRef")
                && self.budget.node::<String>(id.len())
            {
                self.master_refs.push(id.to_string());
            }
        }
    }

    fn list(&mut self, owner: Element<'_>, depth: usize) -> Vec<Paragraph> {
        let Some(list) = owner.child(Ns::Paragraph, "subList") else {
            return Vec::new();
        };
        self.paragraphs(list, depth.saturating_add(1))
    }

    fn paragraphs(&mut self, list: Element<'_>, depth: usize) -> Vec<Paragraph> {
        let deletions = Deletions {
            marks: self.deletion_marks(list),
            depth: 0,
        };
        let outer = std::mem::replace(&mut self.deletions, deletions);
        let mut paragraphs = Vec::new();
        for child in self.expand(list) {
            if !self.budget.alive() {
                break;
            }
            if child.is(Ns::Paragraph, "p") {
                paragraphs.push(self.paragraph(child, depth));
            }
        }
        self.deletions = outer;
        paragraphs.shrink_to_fit();
        paragraphs
    }

    fn caption(&mut self, owner: Element<'_>, depth: usize) -> Caption {
        let Some(caption) = owner.child(Ns::Paragraph, "caption") else {
            return Caption::default();
        };
        let side = match caption.attribute("side") {
            Some("LEFT") => CaptionSide::Left,
            Some("RIGHT") => CaptionSide::Right,
            Some("TOP") => CaptionSide::Top,
            _ => CaptionSide::Bottom,
        };
        Caption {
            side,
            paragraphs: self.list(caption, depth),
        }
    }

    fn table(&mut self, element: Element<'_>, depth: usize) -> Table {
        let mut table = Table {
            rows: element.number("rowCnt").unwrap_or(0),
            cols: element.number("colCnt").unwrap_or(0),
            caption: self.caption(element, depth),
            in_line: treated_as_char(element),
            float: float(element),
            split: match element.attribute("pageBreak") {
                Some("CELL") => TableSplit::BetweenRows,
                Some("TABLE") => TableSplit::Anywhere,
                _ => TableSplit::Never,
            },
            repeats_header: element.attribute("repeatHeader") == Some("1"),
            ..Table::default()
        };
        let padding = vertical_margins(element.child(Ns::Paragraph, "inMargin"));
        for row in element.elements().filter(|e| e.is(Ns::Paragraph, "tr")) {
            for cell in row.elements().filter(|e| e.is(Ns::Paragraph, "tc")) {
                crate::work::add(1);
                if !self.budget.node::<Cell>(0) {
                    return table;
                }
                let address = cell.child(Ns::Paragraph, "cellAddr");
                let span = cell.child(Ns::Paragraph, "cellSpan");
                let at =
                    |element: Option<Element<'_>>, name: &str| element.and_then(|e| e.number(name));
                let stored =
                    at(cell.child(Ns::Paragraph, "cellSz"), "height").map_or(0, u32::cast_signed);
                let margins = if cell.attribute("hasMargin") == Some("1") {
                    vertical_margins(cell.child(Ns::Paragraph, "cellMargin"))
                } else {
                    padding
                };
                let paragraphs = self.list(cell, depth);
                table.cells.push(Cell {
                    row: at(address, "rowAddr").unwrap_or(0),
                    col: at(address, "colAddr").unwrap_or(0),
                    row_span: at(span, "rowSpan").unwrap_or(1).max(1),
                    col_span: at(span, "colSpan").unwrap_or(1).max(1),
                    header: cell.attribute("header") == Some("1"),
                    height: Cell::laid_out(stored, margins, &paragraphs),
                    paragraphs,
                });
            }
        }
        table.cells.shrink_to_fit();
        table
    }

    fn shape(&mut self, element: Element<'_>, depth: usize) -> Shape {
        let mut shape = self.shape_body(element, depth);
        shape.description = comment(element);
        shape.caption = self.caption(element, depth);
        shape.in_line = treated_as_char(element);
        shape.float = float(element);
        shape
    }

    fn shape_body(&mut self, element: Element<'_>, depth: usize) -> Shape {
        crate::work::add(1);
        let mut shape = Shape::default();
        match element.name() {
            "pic" => {
                let item = element
                    .child(Ns::Core, "img")
                    .and_then(|image| image.attribute("binaryItemIDRef"))
                    .and_then(|id| self.bins.get(id).copied());
                shape.kind = ShapeKind::Picture { bin_item: item };
            }
            "ole" => {
                let bin_item = element
                    .attribute("binaryItemIDRef")
                    .and_then(|id| self.bins.get(id).copied());
                shape.kind = ShapeKind::Ole { bin_item };
            }
            "chart" => {
                let chart = element
                    .attribute("chartIDRef")
                    .and_then(|path| self.charts.get(&crate::zip::key(path)).copied());
                shape.kind = ShapeKind::Chart { chart };
            }
            "container" => {
                let mut children = Vec::new();
                for child in self.expand(element) {
                    let known = child.ns() == Ns::Paragraph
                        && (child.name() == "pic"
                            || child.name() == "container"
                            || SHAPES.contains(&child.name()));
                    if !self.budget.alive() {
                        break;
                    }
                    if known && depth.saturating_add(1) < self.max_depth {
                        let mut inner = self.shape_body(child, depth.saturating_add(1));
                        inner.description = comment(child);
                        if self.budget.node::<Shape>(inner.description.capacity()) {
                            children.push(inner);
                        }
                    }
                }
                shape.kind = ShapeKind::Group(children);
            }
            "textart" => shape.paragraphs = self.text_art(element),
            _ => {}
        }
        if let Some(text) = element.child(Ns::Paragraph, "drawText") {
            shape.paragraphs = self.list(text, depth);
        }
        shape
    }

    fn text_art(&mut self, element: Element<'_>) -> Vec<Paragraph> {
        let text = element.attribute("text").unwrap_or_default();
        if text.trim().is_empty() || !self.budget.node::<Paragraph>(0) {
            return Vec::new();
        }
        let mut content = Content::default();
        for (at, line) in crate::source::text_art_lines(text).enumerate() {
            crate::work::add(1);
            if at > 0 {
                self.push(&mut content, Inline::LineBreak);
            }
            self.text(&mut content, line, crate::source::NO_CHAR_SHAPE);
        }
        self.flush(&mut content);
        vec![Paragraph {
            content: content.out,
            ..Paragraph::default()
        }]
    }

    fn field(&mut self, element: Element<'_>, depth: usize) -> Field {
        let parameter = |name: &str| {
            element
                .child(Ns::Paragraph, "parameters")
                .into_iter()
                .flat_map(Element::elements)
                .find(|param| param.attribute("name") == Some(name))
                .map(Element::text)
        };
        let command = parameter("Command").unwrap_or_default();
        let kind = match element.attribute("type").unwrap_or_default() {
            "HYPERLINK" | "CROSSREF" => FieldKind::Hyperlink {
                target: crate::source::hyperlink_target(&command),
            },
            "CLICK_HERE" => FieldKind::ClickHere {
                guide: matches!(element.attribute("dirty"), None | Some("0" | "false")).then(
                    || {
                        parameter("Direction")
                            .unwrap_or_else(|| crate::source::click_here_guide(&command))
                    },
                ),
            },
            "MEMO" => {
                let (author, number) = crate::source::memo_command(&command);
                FieldKind::Memo {
                    author: parameter("Author").unwrap_or(author),
                    number,
                    paragraphs: self.list(element, depth),
                }
            }
            "BOOKMARK" => FieldKind::Bookmark {
                name: element.attribute("name").unwrap_or_default().to_string(),
            },
            other => FieldKind::Other(other.to_string()),
        };
        Field { kind }
    }

    fn equation(&mut self, element: Element<'_>, depth: usize) -> Control {
        Control::Equation {
            script: element
                .child(Ns::Paragraph, "script")
                .map(Element::text)
                .unwrap_or_default(),
            description: comment(element),
            caption: self.caption(element, depth),
        }
    }
}

fn part(element: Element<'_>, name: &str) -> String {
    element
        .child(Ns::Paragraph, name)
        .map(Element::text)
        .unwrap_or_default()
}

fn caption_of(element: Element<'_>) -> String {
    element
        .attribute("caption")
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn comment(element: Element<'_>) -> String {
    element
        .child(Ns::Paragraph, "shapeComment")
        .map(Element::text)
        .unwrap_or_default()
}

fn float(element: Element<'_>) -> Option<Float> {
    let pos = element.child(Ns::Paragraph, "pos")?;
    if pos.attribute("treatAsChar") != Some("0") || pos.attribute("vertAlign") != Some("TOP") {
        return None;
    }
    let from = match pos.attribute("vertRelTo")? {
        "PAPER" => FloatEdge::Paper,
        "PAGE" => FloatEdge::Page,
        "PARA" => FloatEdge::Paragraph,
        _ => return None,
    };
    let height = element.child(Ns::Paragraph, "sz")?.number("height")?;
    Some(Float {
        from,
        offset: pos.number("vertOffset")?.cast_signed(),
        height: height.cast_signed(),
    })
}

fn page_body(section: Element<'_>) -> Option<PageBody> {
    let page = section.child(Ns::Paragraph, "pagePr")?;
    let margin = page.child(Ns::Paragraph, "margin")?;
    let at = |element: Element<'_>, name: &str| element.number(name).unwrap_or(0).cast_signed();
    let paper = if page.attribute("landscape") == Some("NARROWLY") {
        at(page, "width")
    } else {
        at(page, "height")
    };
    let top = at(margin, "top").saturating_add(at(margin, "header"));
    let bottom = at(margin, "bottom").saturating_add(at(margin, "footer"));
    Some(PageBody {
        top,
        height: paper.saturating_sub(top).saturating_sub(bottom),
    })
}

fn treated_as_char(element: Element<'_>) -> bool {
    element
        .child(Ns::Paragraph, "pos")
        .is_some_and(|pos| pos.attribute("treatAsChar") == Some("1"))
}

fn note_mark(section: Element<'_>, name: &str) -> Option<NoteMark> {
    let format = section
        .child(Ns::Paragraph, name)?
        .child(Ns::Paragraph, "autoNumFormat")?;
    let character = |attribute: &str| {
        format
            .attribute(attribute)
            .unwrap_or_default()
            .chars()
            .find(|c| !c.is_control())
            .map(String::from)
            .unwrap_or_default()
    };
    Some(NoteMark {
        prefix: character("prefixChar"),
        suffix: character("suffixChar"),
    })
}

fn vertical_margins(margin: Option<Element<'_>>) -> i32 {
    let at = |name: &str| margin.and_then(|e| e.number(name)).unwrap_or(0);
    at("top").saturating_add(at("bottom")).cast_signed()
}

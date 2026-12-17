use std::collections::HashMap;

use crate::hwpx::head::Refs;
use crate::hwpx::head::number;
use crate::hwpx::switch::expanded;
use crate::source::AutoNumberKind;
use crate::source::Caption;
use crate::source::CaptionSide;
use crate::source::Cell;
use crate::source::Control;
use crate::source::Field;
use crate::source::FieldKind;
use crate::source::HeaderFooterKind;
use crate::source::Inline;
use crate::source::NoteKind;
use crate::source::Paragraph;
use crate::source::Section;
use crate::source::Shape;
use crate::source::ShapeKind;
use crate::source::Table;
use crate::xml::Child;
use crate::xml::Element;
use crate::xml::Ns;
use crate::xml::Tree;

const MAX_DEPTH: usize = 128;
const FIRST_LINE_OF_PAGE: u32 = 1;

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

/// Reads one `Contents/sectionN.xml` into a section.
pub(crate) fn read_section(
    tree: &Tree,
    refs: &Refs,
    bins: &HashMap<String, usize>,
    max_depth: usize,
) -> Section {
    let mut reader = Reader {
        refs,
        bins,
        max_depth: max_depth.min(MAX_DEPTH),
        outline: None,
        page_start: None,
    };
    let mut paragraphs = Vec::new();
    if let Some(root) = tree.root() {
        for child in expanded(root) {
            if child.is(Ns::Paragraph, "p") {
                paragraphs.push(reader.paragraph(child, 0));
            }
        }
    }
    Section {
        paragraphs,
        outline_numbering: reader.outline,
        page_start: reader.page_start,
    }
}

struct Reader<'a> {
    refs: &'a Refs,
    bins: &'a HashMap<String, usize>,
    max_depth: usize,
    outline: Option<usize>,
    page_start: Option<u32>,
}

fn push_text(out: &mut Vec<Inline>, text: &str, shape: usize) {
    if text.is_empty() {
        return;
    }
    if let Some(Inline::Text {
        text: last,
        char_shape,
    }) = out.last_mut()
        && *char_shape == shape
    {
        last.push_str(text);
        return;
    }
    out.push(Inline::Text {
        text: text.to_string(),
        char_shape: shape,
    });
}

impl Reader<'_> {
    fn paragraph(&mut self, element: Element<'_>, depth: usize) -> Paragraph {
        crate::work::add(1);
        let mut paragraph = Paragraph {
            para_shape: self
                .refs
                .para_shape(number(element.attribute("paraPrIDRef"))),
            style: self.refs.style(number(element.attribute("styleIDRef"))),
            page_break: element.attribute("pageBreak") == Some("1"),
            column_break: element.attribute("columnBreak") == Some("1"),
            ..Paragraph::default()
        };
        let mut content = Vec::new();
        for child in expanded(element) {
            if child.is(Ns::Paragraph, "run") {
                self.run(child, depth, &mut content);
            } else if child.is(Ns::Paragraph, "linesegarray") {
                paragraph.starts_page = child
                    .child(Ns::Paragraph, "lineseg")
                    .and_then(|segment| number(segment.attribute("flags")))
                    .is_some_and(|flags| flags & FIRST_LINE_OF_PAGE != 0);
            }
        }
        paragraph.content = content;
        paragraph
    }

    fn run(&mut self, run: Element<'_>, depth: usize, out: &mut Vec<Inline>) {
        let shape = self.refs.char_shape(number(run.attribute("charPrIDRef")));
        for child in expanded(run) {
            crate::work::add(1);
            match child.name() {
                "t" if child.ns() == Ns::Paragraph => text(child, shape, out),
                "ctrl" if child.ns() == Ns::Paragraph => {
                    for control in expanded(child) {
                        if let Some(made) = self.control(control, depth) {
                            out.push(Inline::Control(Box::new(made)));
                        }
                    }
                }
                _ => {
                    if let Some(made) = self.control(child, depth) {
                        out.push(Inline::Control(Box::new(made)));
                    }
                }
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
        if depth >= self.max_depth {
            return None;
        }
        match name {
            "tbl" => Some(Control::Table(self.table(element, depth))),
            "pic" | "container" => Some(Control::Shape(self.shape(element, depth))),
            "equation" => Some(self.equation(element, depth)),
            _ if SHAPES.contains(&name) => Some(Control::Shape(self.shape(element, depth))),
            "footNote" | "endNote" => Some(Control::Note {
                kind: if name == "footNote" {
                    NoteKind::Footnote
                } else {
                    NoteKind::Endnote
                },
                paragraphs: self.list(element, depth),
            }),
            "header" | "footer" => Some(Control::HeaderFooter {
                kind: if name == "header" {
                    HeaderFooterKind::Header
                } else {
                    HeaderFooterKind::Footer
                },
                paragraphs: self.list(element, depth),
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
                number: number(element.attribute("num")).unwrap_or(0),
            }),
            "fieldBegin" => Some(Control::FieldBegin(field(element))),
            "fieldEnd" => Some(Control::FieldEnd),
            _ => None,
        }
    }

    fn section_properties(&mut self, element: Element<'_>) {
        self.outline = self
            .refs
            .numbering(number(element.attribute("outlineShapeIDRef")));
        if let Some(start) = element.child(Ns::Paragraph, "startNum") {
            self.page_start = number(start.attribute("page")).filter(|page| *page > 0);
        }
    }

    fn list(&mut self, owner: Element<'_>, depth: usize) -> Vec<Paragraph> {
        let Some(list) = owner.child(Ns::Paragraph, "subList") else {
            return Vec::new();
        };
        let mut paragraphs = Vec::new();
        for child in expanded(list) {
            if child.is(Ns::Paragraph, "p") {
                paragraphs.push(self.paragraph(child, depth.saturating_add(1)));
            }
        }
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
            rows: number(element.attribute("rowCnt")).unwrap_or(0),
            cols: number(element.attribute("colCnt")).unwrap_or(0),
            caption: self.caption(element, depth),
            ..Table::default()
        };
        for row in element.elements().filter(|e| e.is(Ns::Paragraph, "tr")) {
            for cell in row.elements().filter(|e| e.is(Ns::Paragraph, "tc")) {
                crate::work::add(1);
                let address = cell.child(Ns::Paragraph, "cellAddr");
                let span = cell.child(Ns::Paragraph, "cellSpan");
                let at = |element: Option<Element<'_>>, name: &str| {
                    element.and_then(|e| number(e.attribute(name)))
                };
                table.cells.push(Cell {
                    row: at(address, "rowAddr").unwrap_or(0),
                    col: at(address, "colAddr").unwrap_or(0),
                    row_span: at(span, "rowSpan").unwrap_or(1).max(1),
                    col_span: at(span, "colSpan").unwrap_or(1).max(1),
                    paragraphs: self.list(cell, depth),
                });
            }
        }
        table
    }

    fn shape(&mut self, element: Element<'_>, depth: usize) -> Shape {
        let mut shape = self.shape_body(element, depth);
        shape.description = comment(element);
        shape.caption = self.caption(element, depth);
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
            "container" => {
                let mut children = Vec::new();
                for child in expanded(element) {
                    let known = child.ns() == Ns::Paragraph
                        && (child.name() == "pic"
                            || child.name() == "container"
                            || SHAPES.contains(&child.name()));
                    if known && depth.saturating_add(1) < self.max_depth {
                        let mut inner = self.shape_body(child, depth.saturating_add(1));
                        inner.description = comment(child);
                        children.push(inner);
                    }
                }
                shape.kind = ShapeKind::Group(children);
            }
            _ => {}
        }
        if let Some(text) = element.child(Ns::Paragraph, "drawText") {
            shape.paragraphs = self.list(text, depth);
        }
        shape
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

fn comment(element: Element<'_>) -> String {
    element
        .child(Ns::Paragraph, "shapeComment")
        .map(Element::text)
        .unwrap_or_default()
}

fn text(element: Element<'_>, shape: usize, out: &mut Vec<Inline>) {
    for child in element.children() {
        match child {
            Child::Text(text) => push_text(out, text, shape),
            Child::Element(inner) if inner.ns() == Ns::Paragraph => match inner.name() {
                "lineBreak" => out.push(Inline::LineBreak),
                "tab" => out.push(Inline::Tab),
                "nbSpace" | "fwSpace" => push_text(out, " ", shape),
                "hyphen" | "hypen" => push_text(out, "-", shape),
                _ => {}
            },
            Child::Element(_) => {}
        }
    }
}

fn field(element: Element<'_>) -> Field {
    let command = element
        .child(Ns::Paragraph, "parameters")
        .into_iter()
        .flat_map(Element::elements)
        .find(|param| param.attribute("name") == Some("Command"))
        .map(Element::text)
        .unwrap_or_default();
    let kind = match element.attribute("type").unwrap_or_default() {
        "HYPERLINK" => FieldKind::Hyperlink {
            target: crate::source::hyperlink_target(&command),
        },
        "CLICK_HERE" => FieldKind::ClickHere,
        other => FieldKind::Other(other.to_string()),
    };
    Field { kind }
}

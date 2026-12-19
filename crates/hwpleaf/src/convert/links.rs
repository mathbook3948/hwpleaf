use std::collections::HashSet;

use crate::budget::Budget;
use crate::source;
use crate::source::Control;
use crate::source::FieldKind;

const SCHEMES: [&str; 5] = ["http", "https", "mailto", "ftp", "tel"];
const PARAGRAPH_ANCHOR: &str = "para-";

#[derive(Debug, Default)]
pub(super) struct Index {
    requested: Vec<String>,
    bookmarks: HashSet<String>,
    paragraphs: HashSet<u32>,
}

#[derive(Debug, Default)]
pub(super) struct Links {
    index: Index,
    used: HashSet<String>,
    placed: HashSet<String>,
}

pub(super) fn paragraph_anchor(id: u32) -> String {
    format!("{PARAGRAPH_ANCHOR}{id}")
}

impl Links {
    pub(super) fn build(document: &source::Document, budget: &mut Budget) -> Self {
        let mut index = Index::default();
        for section in &document.sections {
            collect(&section.paragraphs, &mut index, budget);
        }
        let mut links = Self {
            index,
            used: HashSet::new(),
            placed: HashSet::new(),
        };
        let requested = std::mem::take(&mut links.index.requested);
        for target in &requested {
            if let Some(resolved) = links.resolve(target)
                && let Some(anchor) = resolved.strip_prefix('#')
                && budget.node::<String>(anchor.len())
            {
                links.used.insert(anchor.to_string());
            }
        }
        links
    }

    pub(super) fn resolve(&self, target: &str) -> Option<String> {
        if let Some(id) = target.strip_prefix("?#") {
            let id: u32 = id.trim().parse().ok()?;
            return self
                .index
                .paragraphs
                .contains(&id)
                .then(|| format!("#{}", paragraph_anchor(id)));
        }
        if let Some(name) = target
            .strip_prefix('#')
            .or_else(|| target.strip_prefix('?'))
        {
            return self
                .index
                .bookmarks
                .get(name.trim())
                .map(|anchor| format!("#{anchor}"));
        }
        if !has_safe_address(target) {
            return None;
        }
        if target.len() >= 4 && target[..4].eq_ignore_ascii_case("www.") {
            return Some(format!("http://{target}"));
        }
        Some(target.to_string())
    }

    pub(super) fn wants(&self, anchor: &str) -> bool {
        self.used.contains(anchor)
    }

    pub(super) fn place(&mut self, anchor: &str, budget: &mut Budget) -> bool {
        if !self.wants(anchor) || self.placed.contains(anchor) {
            return false;
        }
        if !budget.node::<String>(anchor.len()) {
            return false;
        }
        self.placed.insert(anchor.to_string());
        true
    }
}

fn has_safe_address(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    if lower.starts_with("www.") {
        return true;
    }
    lower
        .split_once(':')
        .is_some_and(|(scheme, rest)| SCHEMES.contains(&scheme) && !rest.is_empty())
}

impl Index {
    fn bookmark(&mut self, name: &str, budget: &mut Budget) {
        let key = name.trim();
        if !key.is_empty() && !self.bookmarks.contains(key) && budget.node::<String>(key.len()) {
            self.bookmarks.insert(key.to_string());
        }
    }
}

fn collect(paragraphs: &[source::Paragraph], index: &mut Index, budget: &mut Budget) {
    for paragraph in paragraphs {
        crate::work::add(1);
        if paragraph.id != 0
            && !index.paragraphs.contains(&paragraph.id)
            && budget.bytes(size_of::<u32>().saturating_mul(4))
        {
            index.paragraphs.insert(paragraph.id);
        }
        for inline in &paragraph.content {
            let source::Inline::Control(control) = inline else {
                continue;
            };
            match &**control {
                Control::FieldBegin(field) => match &field.kind {
                    FieldKind::Hyperlink { target }
                        if (target.starts_with('#') || target.starts_with('?'))
                            && budget.node::<String>(target.capacity()) =>
                    {
                        index.requested.push(target.clone());
                    }
                    FieldKind::Bookmark { name } => index.bookmark(name, budget),
                    _ => {}
                },
                Control::Bookmark(name) => index.bookmark(name, budget),
                Control::Table(table) => {
                    for cell in &table.cells {
                        collect(&cell.paragraphs, index, budget);
                    }
                    collect(&table.caption.paragraphs, index, budget);
                }
                Control::Shape(shape) => collect_shape(shape, index, budget),
                Control::Note { paragraphs, .. } => collect(paragraphs, index, budget),
                Control::Equation { caption, .. } => collect(&caption.paragraphs, index, budget),
                Control::HeaderFooter { .. }
                | Control::HidePage { .. }
                | Control::Form { .. }
                | Control::FieldEnd
                | Control::AutoNumber { .. }
                | Control::Ruby { .. }
                | Control::Overlap { .. }
                | Control::Hidden { .. } => {}
            }
        }
    }
}

fn collect_shape(shape: &source::Shape, index: &mut Index, budget: &mut Budget) {
    collect(&shape.paragraphs, index, budget);
    collect(&shape.caption.paragraphs, index, budget);
    if let source::ShapeKind::Group(children) = &shape.kind {
        for child in children {
            collect_shape(child, index, budget);
        }
    }
}

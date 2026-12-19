use crate::budget::Budget;
use crate::model::Block;
use crate::model::Document;
use crate::model::MasterPages;
use crate::model::Pages;
use crate::model::RunningKind;

use super::Blocks;
use super::COPIES;
use super::Kind;
use super::Layout;
use super::inline::SLOT;
use super::render_block;

const RUNNING_ALLOWANCE: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Default)]
struct Slots {
    header: [Option<usize>; 2],
    footer: [Option<usize>; 2],
    hide_header: bool,
    hide_footer: bool,
    hide_master: bool,
    master: Option<usize>,
}

impl Slots {
    fn set(&mut self, kind: RunningKind, pages: Pages, index: usize) {
        let slots = match kind {
            RunningKind::Header => &mut self.header,
            RunningKind::Footer => &mut self.footer,
        };
        let (even, odd) = match pages {
            Pages::Both => (true, true),
            Pages::Even => (true, false),
            Pages::Odd => (false, true),
        };
        if even {
            slots[0] = Some(index);
        }
        if odd {
            slots[1] = Some(index);
        }
    }

    fn header_for(&self, number: usize) -> Option<usize> {
        if self.hide_header {
            None
        } else {
            self.header[number % 2]
        }
    }

    fn footer_for(&self, number: usize) -> Option<usize> {
        if self.hide_footer {
            None
        } else {
            self.footer[number % 2]
        }
    }
}

struct Page {
    text: String,
    slots: Slots,
    ends_section: bool,
    in_section: usize,
    passed: usize,
}

impl Page {
    fn master_for(&self, masters: &[&MasterPages], number: usize) -> Option<usize> {
        if self.slots.hide_master {
            return None;
        }
        let master = masters.get(self.slots.master?)?;
        let numbered = u32::try_from(self.in_section).ok().and_then(|page| {
            master
                .numbered
                .binary_search_by_key(&page, |(number, _)| *number)
                .ok()
        });
        if let Some(at) = numbered {
            master.numbered.get(at).map(|(_, index)| *index)
        } else if self.ends_section && master.last.is_some() {
            master.last
        } else if number.is_multiple_of(2) {
            master.even
        } else {
            master.odd
        }
    }
}

#[derive(Default)]
struct Showings {
    templates: Vec<Option<Template>>,
    repeated: usize,
}

struct Template {
    text: String,
    numbered: bool,
    length: usize,
}

pub(super) fn render_pages(document: &Document, budget: &mut Budget) -> String {
    let mut lists = Layout::default();
    let (pages, masters) = body_pages(document, &mut lists, budget);
    let mut out = Blocks::default();
    let shown = pages.iter().filter(|page| !page.text.is_empty()).count();
    let mut number = 0usize;
    let mut showings = Showings::default();
    let mut body = 0usize;
    for page in pages.iter().filter(|page| !page.text.is_empty()) {
        number = number.saturating_add(1).saturating_add(page.passed);
        if shown > 1 {
            out.push(&format!("<!-- page {number} -->"), Kind::Other);
        }
        if let Some(text) = running_for(
            document,
            page.slots.header_for(number),
            number,
            body,
            &mut showings,
            budget,
        ) {
            out.push(
                &format!("<!-- header -->\n{text}\n<!-- /header -->"),
                Kind::Other,
            );
        }
        if let Some(text) = running_for(
            document,
            page.master_for(&masters, number),
            number,
            body,
            &mut showings,
            budget,
        ) {
            out.push(
                &format!("<!-- master page -->\n{text}\n<!-- /master page -->"),
                Kind::Other,
            );
        }
        out.push(&page.text, Kind::Other);
        body = body.saturating_add(page.text.len());
        if let Some(text) = running_for(
            document,
            page.slots.footer_for(number),
            number,
            body,
            &mut showings,
            budget,
        ) {
            out.push(
                &format!("<!-- footer -->\n{text}\n<!-- /footer -->"),
                Kind::Other,
            );
        }
    }
    out.take()
}

fn render_running(document: &Document, index: usize, budget: &mut Budget) -> Option<Template> {
    let running = document.running.get(index)?;
    crate::work::add(running.blocks.len());
    let numbered = running.numbered;
    let mut lists = Layout::default();
    let mut blocks = Blocks::default();
    for block in &running.blocks {
        crate::work::add(1);
        if let Some((text, kind)) = render_block(block, &mut lists, budget) {
            blocks.push(&text, kind);
        }
    }
    let text = blocks.take();
    Some(Template {
        text,
        numbered,
        length: 0,
    })
}

fn splice(template: &Template, number: usize, budget: &mut Budget) -> Option<String> {
    crate::work::add(template.text.len());
    if !budget.bytes(template.text.len().saturating_mul(COPIES)) {
        return None;
    }
    let shown = if template.numbered {
        number.to_string()
    } else {
        String::new()
    };
    Some(template.text.replace(SLOT, &shown))
}

fn running_for(
    document: &Document,
    index: Option<usize>,
    number: usize,
    body: usize,
    showings: &mut Showings,
    budget: &mut Budget,
) -> Option<String> {
    let index = index?;
    let first = showings.templates.get(index).is_none_or(Option::is_none);
    if first {
        let template = render_running(document, index, budget)?;
        if !budget.node::<Option<Template>>(0) {
            return None;
        }
        if showings.templates.len() <= index {
            showings
                .templates
                .resize_with(index.saturating_add(1), || None);
        }
        *showings.templates.get_mut(index)? = Some(template);
    }
    let template = showings.templates.get_mut(index)?.as_mut()?;
    if template.text.is_empty() {
        return None;
    }
    if !first
        && showings.repeated.saturating_add(template.length)
            > body.saturating_add(RUNNING_ALLOWANCE)
    {
        return None;
    }
    let text = splice(template, number, budget)?;
    if first {
        template.length = text.len();
    } else {
        showings.repeated = showings.repeated.saturating_add(text.len());
    }
    Some(text)
}

fn body_pages<'d>(
    document: &'d Document,
    lists: &mut Layout,
    budget: &mut Budget,
) -> (Vec<Page>, Vec<&'d MasterPages>) {
    let mut pages = Vec::new();
    let mut masters = Vec::new();
    let mut in_section = 1usize;
    let mut passed = 0usize;
    let mut current = Blocks::default();
    let mut has_content = false;
    let mut slots = Slots::default();
    for block in &document.blocks {
        match block {
            Block::PageBreak | Block::PageWithin => {
                if has_content {
                    lists.open.clear();
                    pages.push(Page {
                        text: current.take(),
                        slots,
                        ends_section: false,
                        in_section,
                        passed: std::mem::take(&mut passed),
                    });
                    in_section = in_section.saturating_add(1);
                    slots.hide_header = false;
                    slots.hide_footer = false;
                    slots.hide_master = false;
                    has_content = false;
                } else if matches!(block, Block::PageWithin) {
                    in_section = in_section.saturating_add(1);
                    passed = passed.saturating_add(1);
                }
                continue;
            }
            Block::MasterPages(master) => {
                if let Some(page) = pages.last_mut().filter(|_| !has_content) {
                    page.ends_section = true;
                }
                slots.master = budget
                    .bytes(size_of::<&MasterPages>())
                    .then_some(masters.len());
                if slots.master.is_some() {
                    masters.push(master);
                }
                in_section = 1;
                continue;
            }
            Block::Running {
                kind,
                pages: applies,
                index,
            } => {
                slots.set(*kind, *applies, *index);
                continue;
            }
            Block::Hide {
                header,
                footer,
                master_page,
            } => {
                slots.hide_header |= *header;
                slots.hide_footer |= *footer;
                slots.hide_master |= *master_page;
                continue;
            }
            Block::Paragraph(_) | Block::Table(_) => {}
        }
        let Some((text, kind)) = render_block(block, lists, budget) else {
            if !budget.alive() {
                break;
            }
            continue;
        };
        current.push(&text, kind);
        has_content = true;
    }
    pages.push(Page {
        text: current.take(),
        slots,
        ends_section: true,
        in_section,
        passed,
    });
    (pages, masters)
}

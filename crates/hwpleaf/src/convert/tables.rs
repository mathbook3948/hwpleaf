use crate::convert::Converter;
use crate::convert::first_char;
use crate::convert::last_char;
use crate::convert::lone_equation_is_display;
use crate::convert::space;
use crate::model;
use crate::model::Block;
use crate::model::Inline;
use crate::model::Role;
use crate::source;
use crate::source::CaptionSide;
use crate::source::Cell;
use crate::source::Table;

impl Converter<'_> {
    /// Appends a table, with its caption before or after it, to `after`. A table that frames one
    /// cell, its only cell or the one cell that is not empty, is a frame around that cell's
    /// content, as a text box is, so its content is appended as blocks. A table of one column,
    /// or one that holds a table in a cell, that fills no two cells that share a row is a frame
    /// that stacks its filled cells, so their content is appended as blocks in row order. A table of one row whose
    /// filled cells each hold one paragraph of body text is a line of boxes side by side and is
    /// appended as one paragraph of those texts. When the table sits in its line `in_text`, with
    /// text on both sides of it, and its content is one paragraph of body text without a caption,
    /// that text is returned as inlines for the line.
    pub(super) fn table(
        &mut self,
        table: &Table,
        in_text: bool,
        after: &mut Vec<Block>,
    ) -> Vec<Inline> {
        let mut caption = Vec::new();
        self.paragraphs(&table.caption.paragraphs, false, &mut caption);
        let before_table = matches!(table.caption.side, CaptionSide::Top | CaptionSide::Left);
        if before_table {
            after.append(&mut caption);
        }
        let content = if let Some(cell) = framed(table) {
            let mut content = Vec::new();
            self.paragraphs(&cell.paragraphs, false, &mut content);
            Some(content)
        } else if let Some(cells) = stacked(table) {
            let mut content = Vec::new();
            for cell in cells {
                self.paragraphs(&cell.paragraphs, false, &mut content);
            }
            Some(content)
        } else if let Some(mut converted) = self.grid(table) {
            if let Some(line) = line_of_boxes(table, &mut converted) {
                Some(vec![Block::Paragraph(line)])
            } else {
                self.block(after, Block::Table(converted));
                None
            }
        } else {
            None
        };
        if let Some(mut content) = content {
            if table.in_line
                && in_text
                && caption.is_empty()
                && let Some(inlines) = text_in_line(&mut content)
            {
                return inlines;
            }
            after.append(&mut content);
        }
        after.append(&mut caption);
        Vec::new()
    }

    fn grid(&mut self, table: &Table) -> Option<model::Table> {
        crate::work::add(table.cells.len());
        let per_cell = size_of::<usize>().saturating_add(size_of::<u32>());
        if !self
            .budget
            .bytes(table.cells.len().saturating_mul(per_cell))
        {
            return None;
        }
        let mut order: Vec<usize> = (0..table.cells.len()).collect();
        order.sort_by_key(|&index| {
            table
                .cells
                .get(index)
                .map_or((u32::MAX, u32::MAX), |cell| (cell.row, cell.col))
        });
        let mut present: Vec<u32> = table.cells.iter().map(|cell| cell.row).collect();
        present.sort_unstable();
        present.dedup();
        if !self
            .budget
            .bytes(present.len().saturating_mul(size_of::<model::Row>()))
        {
            return None;
        }
        let mut rows: Vec<model::Row> = vec![model::Row::default(); present.len()];
        for index in order {
            let Some(cell) = table.cells.get(index) else {
                continue;
            };
            let Ok(first) = present.binary_search(&cell.row) else {
                continue;
            };
            let end = cell.row.saturating_add(cell.row_span.max(1));
            let last = present.partition_point(|row| *row < end);
            let spanned = last.saturating_sub(first).max(1);
            let mut blocks = Vec::new();
            self.paragraphs(&cell.paragraphs, false, &mut blocks);
            blocks.shrink_to_fit();
            if !self.budget.node::<model::Cell>(0) {
                break;
            }
            if let Some(row) = rows.get_mut(first) {
                row.cells.push(model::Cell {
                    blocks,
                    columns: cell.col_span.max(1),
                    rows: u32::try_from(spanned).unwrap_or(u32::MAX),
                });
            }
        }
        for row in &mut rows {
            row.cells.shrink_to_fit();
        }
        (!rows.is_empty()).then_some(model::Table { rows })
    }
}

fn framed(table: &Table) -> Option<&Cell> {
    if let [cell] = table.cells.as_slice() {
        return Some(cell);
    }
    crate::work::add(table.cells.len());
    let mut filled = table.cells.iter().filter(|cell| !is_empty(cell));
    match (filled.next(), filled.next()) {
        (Some(cell), None) => Some(cell),
        _ => None,
    }
}

fn stacked(table: &Table) -> Option<Vec<&Cell>> {
    crate::work::add(table.cells.len());
    if table.cells.iter().any(|cell| cell.header) {
        return None;
    }
    let mut cells: Vec<&Cell> = table.cells.iter().filter(|cell| !is_empty(cell)).collect();
    let one_column = table.cells.iter().all(|cell| cell.col == 0);
    if !one_column && !cells.iter().any(|cell| holds_table(cell)) {
        return None;
    }
    cells.sort_by_key(|cell| (cell.row, cell.col));
    let shared = cells.windows(2).any(|pair| match pair {
        [first, second] => second.row < first.row.saturating_add(first.row_span.max(1)),
        _ => false,
    });
    (!shared).then_some(cells)
}

fn holds_table(cell: &Cell) -> bool {
    cell.paragraphs.iter().any(|paragraph| {
        crate::work::add(paragraph.content.len());
        paragraph.content.iter().any(|inline| match inline {
            source::Inline::Control(control) => matches!(**control, source::Control::Table(_)),
            _ => false,
        })
    })
}

fn line_of_boxes(table: &Table, converted: &mut model::Table) -> Option<model::Paragraph> {
    let [row] = converted.rows.as_mut_slice() else {
        return None;
    };
    let first = table.cells.first()?.row;
    if table.cells.iter().any(|cell| cell.row != first) {
        return None;
    }
    let mut sources: Vec<&Cell> = table.cells.iter().collect();
    sources.sort_by_key(|cell| cell.col);
    if sources.len() != row.cells.len() {
        return None;
    }
    let mut filled = Vec::new();
    for (source, cell) in sources.iter().zip(row.cells.iter_mut()) {
        if is_empty(source) {
            continue;
        }
        match cell.blocks.as_mut_slice() {
            [Block::Paragraph(paragraph)] if paragraph.role == Role::Body => {
                filled.push(&mut paragraph.inlines);
            }
            _ => return None,
        }
    }
    if filled.len() < 2 {
        return None;
    }
    let mut inlines = Vec::new();
    for part in filled {
        let blank = |c: Option<char>| c.is_some_and(char::is_whitespace);
        if !inlines.is_empty() && !blank(last_char(&inlines)) && !blank(first_char(part)) {
            inlines.push(space());
        }
        inlines.append(part);
    }
    in_line_math(&mut inlines);
    lone_equation_is_display(&mut inlines);
    Some(model::Paragraph {
        role: Role::Body,
        inlines,
    })
}

/// The inlines of `content` when it is one paragraph of body text, which a box sitting in its
/// line between text writes in that line, with its math kept in the line.
pub(super) fn text_in_line(content: &mut [Block]) -> Option<Vec<Inline>> {
    let [Block::Paragraph(paragraph)] = content else {
        return None;
    };
    if paragraph.role != Role::Body {
        return None;
    }
    let mut inlines = std::mem::take(&mut paragraph.inlines);
    in_line_math(&mut inlines);
    Some(inlines)
}

fn in_line_math(inlines: &mut [Inline]) {
    for inline in inlines {
        if let Inline::Math { display, .. } = inline {
            *display = false;
        }
    }
}

fn is_empty(cell: &Cell) -> bool {
    cell.paragraphs.iter().all(|paragraph| {
        crate::work::add(paragraph.content.len());
        paragraph.content.iter().all(|inline| match inline {
            source::Inline::Text { text, .. } => text.trim().is_empty(),
            source::Inline::LineBreak | source::Inline::Tab => true,
            source::Inline::Control(_) => false,
        })
    })
}

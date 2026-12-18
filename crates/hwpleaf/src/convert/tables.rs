use crate::convert::Converter;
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
    /// cell, its only cell or a filled cell below a first row of empty ones with every other cell
    /// empty, is a frame around that cell's content, as a text box is, so its content is appended
    /// as blocks, or, when the table sits in its line `in_text`, with text on both sides of it,
    /// and frames one paragraph of body text without a caption, returned as inlines for that line.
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
        if let Some(cell) = framed(table) {
            let mut content = Vec::new();
            self.paragraphs(&cell.paragraphs, false, &mut content);
            if table.in_line
                && in_text
                && caption.is_empty()
                && let [Block::Paragraph(paragraph)] = content.as_mut_slice()
                && paragraph.role == Role::Body
            {
                return std::mem::take(&mut paragraph.inlines);
            }
            after.append(&mut content);
        } else if let Some(converted) = self.grid(table) {
            self.block(after, Block::Table(converted));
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
        (!rows.is_empty()).then_some(model::Table { rows })
    }
}

fn framed(table: &Table) -> Option<&Cell> {
    if let [cell] = table.cells.as_slice() {
        return Some(cell);
    }
    let mut filled = table.cells.iter().filter(|cell| !is_empty(cell));
    let (Some(cell), None) = (filled.next(), filled.next()) else {
        return None;
    };
    let first_row = table.cells.iter().map(|cell| cell.row).min()?;
    (cell.row > first_row).then_some(cell)
}

fn is_empty(cell: &Cell) -> bool {
    cell.paragraphs.iter().all(|paragraph| {
        paragraph.content.iter().all(|inline| match inline {
            source::Inline::Text { text, .. } => text.trim().is_empty(),
            source::Inline::LineBreak | source::Inline::Tab => true,
            source::Inline::Control(_) => false,
        })
    })
}

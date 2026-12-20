use crate::source::Table;
use crate::source::TableSplit;

pub(super) struct Flow {
    pub(super) pages: u32,
    pub(super) end: i32,
}

pub(super) fn table(table: &Table, start: i32, height: i32) -> Flow {
    let unmoved = Flow {
        pages: 0,
        end: start,
    };
    if height <= 0 || table.split == TableSplit::Never {
        return unmoved;
    }
    let rows = rows(table);
    let blocks = blocks(&rows, table.split);
    let header = if table.repeats_header {
        rows.iter()
            .take_while(|row| row.header)
            .fold(0i32, |sum, row| sum.saturating_add(row.tallest))
    } else {
        0
    };
    let header = if header < height { header } else { 0 };
    let room = height.saturating_sub(header);
    let mut pages = 0u32;
    let mut at = start;
    for block in blocks {
        crate::work::add(1);
        if table.split == TableSplit::BetweenRows
            && at.saturating_add(block) > height
            && at > header
        {
            pages = pages.saturating_add(1);
            at = header;
        }
        at = at.saturating_add(block);
        if table.split == TableSplit::Anywhere && at > height {
            let over = at.saturating_sub(header).saturating_sub(1) / room;
            pages = pages.saturating_add(over.cast_unsigned());
            at = at.saturating_sub(over.saturating_mul(room));
        }
    }
    Flow { pages, end: at }
}

struct Row {
    start: u32,
    tallest: i32,
    spanned: i32,
    end: u32,
    header: bool,
}

fn rows(table: &Table) -> Vec<Row> {
    let mut cells: Vec<_> = table.cells.iter().collect();
    cells.sort_by_key(|cell| cell.row);
    let mut rows = Vec::new();
    let mut index = 0;
    while let Some(first) = cells.get(index) {
        let mut row = Row {
            start: first.row,
            tallest: 0,
            spanned: 0,
            end: first.row.saturating_add(1),
            header: false,
        };
        while let Some(cell) = cells.get(index).filter(|cell| cell.row == first.row) {
            crate::work::add(1);
            if cell.row_span == 1 {
                row.tallest = row.tallest.max(cell.height);
            } else {
                row.spanned = row.spanned.max(cell.height);
            }
            row.end = row.end.max(cell.row.saturating_add(cell.row_span));
            row.header |= cell.header;
            index += 1;
        }
        rows.push(row);
    }
    rows
}

fn blocks(rows: &[Row], split: TableSplit) -> Vec<i32> {
    if split != TableSplit::BetweenRows {
        return rows.iter().map(|row| row.tallest).collect();
    }
    let mut blocks = Vec::new();
    let mut sum = 0i32;
    let mut spanned = 0i32;
    let mut end = 0u32;
    for (index, row) in rows.iter().enumerate() {
        sum = sum.saturating_add(row.tallest);
        spanned = spanned.max(row.spanned);
        end = end.max(row.end);
        let next = rows.get(index + 1);
        if next.is_none_or(|next| next.start >= end) {
            blocks.push(sum.max(spanned));
            sum = 0;
            spanned = 0;
        }
    }
    blocks
}

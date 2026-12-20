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
    let header = if table.repeats_header {
        rows.iter()
            .take_while(|row| row.header)
            .fold(0i32, |sum, row| sum.saturating_add(row.tallest))
    } else {
        0
    };
    let header = if header < height { header } else { 0 };
    let room = height.saturating_sub(header);
    let most = rows
        .iter()
        .fold(0u32, |sum, row| sum.saturating_add(row.lines));
    let mut pages = 0u32;
    let mut at = start;
    for block in blocks(&rows) {
        crate::work::add(1);
        if table.split == TableSplit::BetweenRows
            && at.saturating_add(block) > height
            && at > header
        {
            pages = pages.saturating_add(1);
            at = header;
        }
        at = at.saturating_add(block);
        if (table.split == TableSplit::Anywhere || block > room) && at > height {
            let over = at.saturating_sub(header).saturating_sub(1) / room;
            pages = pages.saturating_add(over.cast_unsigned());
            at = at.saturating_sub(over.saturating_mul(room));
        }
    }
    Flow {
        pages: pages.min(most),
        end: at,
    }
}

struct Row {
    start: u32,
    tallest: i32,
    spanned: i32,
    end: u32,
    header: bool,
    lines: u32,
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
            lines: 0,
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
            let lines = cell.paragraphs.iter().fold(0usize, |sum, paragraph| {
                let laid_out = usize::try_from(paragraph.extent.lines).unwrap_or(usize::MAX);
                sum.saturating_add(paragraph.lines.max(laid_out).max(1))
            });
            row.lines = row.lines.max(u32::try_from(lines).unwrap_or(u32::MAX));
            index += 1;
        }
        rows.push(row);
    }
    rows
}

fn blocks(rows: &[Row]) -> Vec<i32> {
    let mut blocks = Vec::new();
    let mut sum = 0i32;
    let mut tallest = 0i32;
    let mut end = 0u32;
    for (index, row) in rows.iter().enumerate() {
        tallest = tallest.max(sum.saturating_add(row.spanned));
        sum = sum.saturating_add(row.tallest);
        end = end.max(row.end);
        if rows.get(index + 1).is_none_or(|next| next.start >= end) {
            blocks.push(sum.max(tallest));
            sum = 0;
            tallest = 0;
        }
    }
    blocks
}

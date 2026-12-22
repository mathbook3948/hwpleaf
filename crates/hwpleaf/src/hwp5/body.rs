use std::collections::HashMap;
use std::collections::VecDeque;

use crate::budget::Budget;
use crate::budget::MAP_ENTRY;
use crate::hwp5::records::Cursor;
use crate::hwp5::records::Fields;
use crate::hwp5::records::Record;
use crate::hwp5::records::decode_units;
use crate::le;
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
use crate::source::Memo;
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

const OVERLAP_FRAMES: [(char, Frame); 14] = [
    ('\u{3000}', Frame::None),
    ('\u{25EF}', Frame::Circle),
    ('\u{25CF}', Frame::ReversedCircle),
    ('\u{25A1}', Frame::Square),
    ('\u{25A0}', Frame::ReversedSquare),
    ('\u{25B3}', Frame::Other),
    ('\u{25B2}', Frame::Other),
    ('\u{263C}', Frame::Other),
    ('\u{25C7}', Frame::Other),
    ('\u{25C6}', Frame::Other),
    ('\u{25A2}', Frame::Other),
    ('\u{2672}', Frame::Other),
    ('\u{267A}', Frame::Other),
    ('\u{267B}', Frame::Other),
];

const PARA_HEADER: u16 = 0x42;
const PARA_TEXT: u16 = 0x43;
const PARA_CHAR_SHAPE: u16 = 0x44;
const PARA_LINE_SEG: u16 = 0x45;
const CTRL_HEADER: u16 = 0x47;
const LIST_HEADER: u16 = 0x48;
const SHAPE_COMPONENT: u16 = 0x4C;
const TABLE: u16 = 0x4D;
const SHAPE_COMPONENT_OLE: u16 = 0x54;
const SHAPE_COMPONENT_PICTURE: u16 = 0x55;
const SHAPE_COMPONENT_TEXT_ART: u16 = 0x5A;
const FORM_OBJECT: u16 = 0x5B;
const CTRL_DATA: u16 = 0x57;
const EQEDIT: u16 = 0x58;
const MEMO_LIST: u16 = 0x5D;
const PAGE_DEFINITION: u16 = 0x49;
const FOOTNOTE_SHAPE: u16 = 0x4A;

const SECTION_DEFINITION: u32 = id(b"secd");
const PAPER_WIDTH_AT: usize = 0;
const PAPER_HEIGHT_AT: usize = 4;
const PAGE_TOP_MARGIN_AT: usize = 16;
const PAGE_BOTTOM_MARGIN_AT: usize = 20;
const PAGE_HEADER_MARGIN_AT: usize = 24;
const PAGE_FOOTER_MARGIN_AT: usize = 28;
const PAGE_ATTRIBUTES_AT: usize = 36;
const LANDSCAPE: u32 = 1;
const TABLE_SPLIT_BITS: u32 = 3;
const TABLE_REPEATS_HEADER: u32 = 1 << 2;
const TABLE_TOP_PADDING_AT: usize = 14;
const COLUMN_DEFINITION: u32 = id(b"cold");
const TABLE_CONTROL: u32 = id(b"tbl ");
const SHAPE_CONTROL: u32 = id(b"gso ");
const EQUATION: u32 = id(b"eqed");
const FOOTNOTE: u32 = id(b"fn  ");
const ENDNOTE: u32 = id(b"en  ");
const HEADER: u32 = id(b"head");
const FOOTER: u32 = id(b"foot");
const BOOKMARK: u32 = id(b"bokm");
const AUTO_NUMBER: u32 = id(b"atno");
const RUBY: u32 = id(b"tdut");
const OVERLAP: u32 = id(b"tcps");
const FIELD_START: u16 = 3;
const UNKNOWN_FIELD: u32 = id(b"%unk");
const MEMO_FIELD: u32 = id(b"%%me");
const MEMO_COMMAND: &str = "MEMO/";
const HIDDEN_COMMENT: u32 = id(b"tcmt");
const PAGE_HIDING: u32 = id(b"pghd");
const FORM: u32 = id(b"form");
const PICTURE: u32 = id(b"$pic");
const OLE: u32 = id(b"$ole");
const CONTAINER: u32 = id(b"$con");
const TEXT_ART: u32 = id(b"$tat");
const HYPERLINK: u32 = id(b"%hlk");
const CLICK_HERE: u32 = id(b"%clk");
const FIELD_FILLED: u32 = 1 << 15;
const CROSS_REFERENCE: u32 = id(b"%xrf");
const BOOKMARK_FIELD: u32 = id(b"%bmk");

const PICTURE_BIN_ITEM_AT: usize = 71;
const TEXT_ART_TEXT_AT: usize = 32;
const OLE_BIN_ITEM_AT: usize = 12;
const COMMON_DESCRIPTION_AT: usize = 44;
const CELL_ATTRIBUTES_AT: usize = 4;
const CELL_COLUMN_AT: usize = 8;
const CELL_TOP_MARGIN_AT: usize = 28;
const HEADER_CELL: u32 = 1 << 18;
const OWN_MARGINS: u32 = 1 << 16;
const CAPTION_DIRECTION_AT: usize = 8;
const MASTER_PAGE_AREA_AT: usize = 8;
const MASTER_PAGE_KIND_AT: usize = 18;
const LAST_MASTER_PAGE: u16 = 3;
const MASTER_PAGE_BITS: [(u32, MasterPages); 3] = [
    (1 << 29, MasterPages::Both),
    (1 << 30, MasterPages::Even),
    (1 << 31, MasterPages::Odd),
];
const UNITS_PER_EXTENDED: usize = 8;
const LINE_SEGMENT_SIZE: usize = 36;
const LINE_SEGMENT_VERTICAL_AT: usize = 4;
const LINE_SEGMENT_FLAGS_AT: usize = 32;
const COLUMN_COUNT_SHIFT: u16 = 2;
const COLUMN_COUNT_MASK: u16 = 0xFF;

const fn id(name: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*name)
}

/// Reads the paragraphs of one `BodyText` section stream, charging every node it builds to
/// `budget`.
pub(crate) fn read_section(
    bytes: &[u8],
    max_depth: usize,
    budget: &mut Budget,
) -> (Section, Vec<Memo>, Vec<MasterPage>) {
    let mut reader = Reader {
        cursor: Cursor::new(bytes),
        budget,
        max_depth: max_depth.min(MAX_DEPTH),
        outline: None,
        page_start: None,
        body: PageBody::default(),
        memos: Vec::new(),
        master_pages: Vec::new(),
        lines: LinePositions::default(),
        columns: None,
        note_marks: NoteMarks::default(),
    };
    let paragraphs = reader.top();
    let section = Section {
        paragraphs,
        outline_numbering: reader.outline,
        page_start: reader.page_start,
        master_pages: Vec::new(),
        body: reader.body,
    };
    (section, reader.memos, reader.master_pages)
}

struct Reader<'r, 'a> {
    cursor: Cursor<'a>,
    budget: &'r mut Budget,
    max_depth: usize,
    outline: Option<usize>,
    page_start: Option<u32>,
    body: PageBody,
    memos: Vec<Memo>,
    master_pages: Vec<MasterPage>,
    lines: LinePositions,
    columns: Option<u32>,
    note_marks: NoteMarks,
}

const FIRST_ROOM: usize = 4;

type Pending = HashMap<u32, VecDeque<Option<Control>>>;

impl<'a> Reader<'_, 'a> {
    fn peek(&self) -> Option<Record<'a>> {
        if self.budget.alive() {
            self.cursor.peek()
        } else {
            None
        }
    }

    fn take(&mut self) -> Option<Record<'a>> {
        self.cursor.take(self.budget)
    }

    fn child(&mut self, level: u16) -> Option<Record<'a>> {
        if self.peek()?.level > level {
            self.take()
        } else {
            None
        }
    }

    fn skip_below(&mut self, level: u16) {
        while self.child(level).is_some() {}
    }

    fn top(&mut self) -> Vec<Paragraph> {
        let mut paragraphs = Vec::new();
        while let Some(record) = self.take() {
            if record.tag == PARA_HEADER {
                paragraphs.push(self.paragraph(record, 0));
            }
            self.skip_below(record.level);
        }
        paragraphs
    }

    fn list(&mut self, header: Record<'a>, depth: usize) -> Vec<Paragraph> {
        let wanted = usize::from(Fields::new(header.data).u16());
        let mut paragraphs = Vec::with_capacity(wanted.min(FIRST_ROOM));
        while let Some(child) = self.child(header.level) {
            if child.tag == PARA_HEADER && paragraphs.len() < wanted {
                paragraphs.push(self.paragraph(child, depth));
            }
            self.skip_below(child.level);
        }
        while paragraphs.len() < wanted {
            let Some(next) = self.peek() else {
                break;
            };
            if next.tag != PARA_HEADER || next.level != header.level {
                break;
            }
            self.take();
            paragraphs.push(self.paragraph(next, depth));
        }
        paragraphs.shrink_to_fit();
        paragraphs
    }

    fn paragraph(&mut self, header: Record<'a>, depth: usize) -> Paragraph {
        let mut fields = Fields::new(header.data);
        fields.skip(8);
        let para_shape = usize::from(fields.u16());
        let style = usize::from(fields.u8());
        let divide = fields.u8();
        fields.skip(6);
        let id = fields.u32();
        let mut paragraph = Paragraph {
            para_shape,
            style,
            id,
            page_break: divide & 0x04 != 0,
            column_break: divide & 0x08 != 0,
            ..Paragraph::default()
        };
        if !self.budget.node::<Paragraph>(0) {
            return paragraph;
        }
        let mut text: &[u8] = &[];
        let mut runs: Vec<(u32, usize)> = Vec::new();
        let mut pending = Pending::new();
        while let Some(record) = self.child(header.level) {
            match record.tag {
                PARA_TEXT => text = record.data,
                PARA_CHAR_SHAPE => {
                    if self.budget.bytes(record.data.len().saturating_mul(2)) {
                        runs = char_shape_runs(record.data);
                    }
                }
                PARA_LINE_SEG => {
                    let segments = record.data.as_chunks::<LINE_SEGMENT_SIZE>().0;
                    paragraph.extent = Extent::read(
                        segments.iter().map(|segment| {
                            let mut fields = Fields::new(segment);
                            fields.seek(LINE_SEGMENT_VERTICAL_AT);
                            let vertical = fields.u32().cast_signed();
                            (vertical, fields.u32().cast_signed())
                        }),
                        self.budget,
                    );
                    if depth == 0 {
                        let lines = segments.iter().map(|segment| {
                            let mut fields = Fields::new(segment);
                            fields.seek(LINE_SEGMENT_VERTICAL_AT);
                            let vertical = Some(fields.u32().cast_signed());
                            fields.seek(LINE_SEGMENT_FLAGS_AT);
                            (vertical, fields.u32())
                        });
                        self.lines.lay_out(&mut paragraph, lines, self.budget);
                    }
                }
                MEMO_LIST => self.memo(record, depth),
                LIST_HEADER if depth == 0 => self.extended_master_page(record),
                CTRL_HEADER => {
                    let id = Fields::new(record.data).u32();
                    let control = self.control(record, depth);
                    if self.budget.node::<Option<Control>>(MAP_ENTRY) {
                        pending.entry(id).or_default().push_back(control);
                    }
                }
                _ => {}
            }
            self.skip_below(record.level);
        }
        paragraph.content = self.content(text, &runs, pending);
        paragraph.content.shrink_to_fit();
        if depth == 0 {
            paragraph.columns = self.columns.take();
        }
        paragraph
    }

    fn extended_master_page(&mut self, header: Record<'a>) {
        let mut fields = Fields::new(header.data);
        fields.seek(MASTER_PAGE_AREA_AT);
        let has_area = fields.u32() > 0 && fields.u32() > 0;
        fields.seek(MASTER_PAGE_KIND_AT);
        let kind = fields.u16();
        let paragraphs = self.list(header, 1);
        let pages = match kind.checked_sub(LAST_MASTER_PAGE) {
            _ if !has_area => return,
            Some(0) => MasterPages::Last,
            Some(page) => MasterPages::Page(u32::from(page)),
            None => return,
        };
        self.master_page(pages, paragraphs);
    }

    fn master_page(&mut self, pages: MasterPages, paragraphs: Vec<Paragraph>) {
        if self.budget.node::<MasterPage>(0) {
            self.master_pages.push(MasterPage { pages, paragraphs });
        }
    }

    fn memo(&mut self, record: Record<'a>, depth: usize) {
        let number = Fields::new(record.data).u32();
        let Some(header) = self
            .peek()
            .filter(|next| next.tag == LIST_HEADER && next.level == record.level)
        else {
            return;
        };
        self.take();
        let paragraphs = self.list(header, depth.saturating_add(1));
        if self.budget.node::<Memo>(0) {
            self.memos.push(Memo {
                section: 0,
                number,
                paragraphs,
            });
        }
    }

    fn content(&mut self, text: &[u8], runs: &[(u32, usize)], mut queues: Pending) -> Vec<Inline> {
        if !self.budget.bytes(text.len().saturating_mul(2)) {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(runs.len().clamp(1, FIRST_ROOM));
        let units = text.as_chunks::<2>().0;
        let mut buffer: Vec<u16> = Vec::with_capacity(units.len());
        let mut buffer_shape = 0usize;
        let mut run = 0usize;
        let mut position = 0usize;
        while let Some(unit) = units.get(position).map(|pair| u16::from_le_bytes(*pair)) {
            if !self.budget.alive() {
                break;
            }
            crate::work::add(1);
            while runs
                .get(run.saturating_add(1))
                .is_some_and(|next| usize::try_from(next.0).is_ok_and(|at| at <= position))
            {
                run = run.saturating_add(1);
            }
            let shape = runs.get(run).map_or(0, |entry| entry.1);
            let width = match unit {
                1..=3 | 11 | 12 | 14..=18 | 21..=23 | 4..=9 | 19 | 20 => UNITS_PER_EXTENDED,
                _ => 1,
            };
            if unit >= 32 || matches!(unit, 24 | 30 | 31) {
                if !buffer.is_empty() && buffer_shape != shape {
                    self.flush(&mut out, &mut buffer, buffer_shape);
                }
                buffer_shape = shape;
                buffer.push(match unit {
                    24 => u16::from(b'-'),
                    30 | 31 => u16::from(b' '),
                    other => other,
                });
                position = position.saturating_add(1);
                continue;
            }
            if matches!(unit, 1..=12 | 14..=23) {
                self.flush(&mut out, &mut buffer, buffer_shape);
            }
            match unit {
                10 => self.push(&mut out, Inline::LineBreak),
                9 => self.push(&mut out, Inline::Tab),
                4 => self.push(&mut out, Inline::Control(Box::new(Control::FieldEnd))),
                1..=3 | 11 | 12 | 14..=18 | 21..=23 => {
                    let wanted = embedded_id(units, position);
                    let mut next = queues.get_mut(&wanted).and_then(VecDeque::pop_front);
                    if next.is_none() && unit == FIELD_START && wanted == MEMO_FIELD {
                        next = queues.get_mut(&UNKNOWN_FIELD).and_then(VecDeque::pop_front);
                    }
                    if let Some(mut control) = next.flatten()
                        && self.budget.node::<Inline>(size_of::<Control>())
                    {
                        control.placed_in(shape);
                        out.push(Inline::Control(Box::new(control)));
                    }
                }
                _ => {}
            }
            position = position.saturating_add(width);
        }
        self.flush(&mut out, &mut buffer, buffer_shape);
        out
    }

    fn push(&mut self, out: &mut Vec<Inline>, inline: Inline) {
        if self.budget.node::<Inline>(inline.heap()) {
            out.push(inline);
        }
    }

    fn flush(&mut self, out: &mut Vec<Inline>, buffer: &mut Vec<u16>, char_shape: usize) {
        if buffer.is_empty() {
            return;
        }
        let text = decode_units(buffer.iter().copied());
        buffer.clear();
        self.push(out, Inline::Text { text, char_shape });
    }

    fn control(&mut self, record: Record<'a>, depth: usize) -> Option<Control> {
        let mut fields = Fields::new(record.data);
        let kind = fields.u32();
        if depth >= self.max_depth {
            return None;
        }
        let control = self.control_of(kind, record, fields, depth)?;
        self.budget.bytes(control.heap()).then_some(control)
    }

    fn control_of(
        &mut self,
        kind: u32,
        record: Record<'a>,
        mut fields: Fields<'a>,
        depth: usize,
    ) -> Option<Control> {
        match kind {
            SECTION_DEFINITION => {
                let attributes = fields.u32();
                fields.skip(10);
                let numbering = fields.u16();
                let page = fields.u16();
                self.outline = usize::from(numbering).checked_sub(1);
                self.page_start = (page > 0).then_some(u32::from(page));
                let mut kinds = MASTER_PAGE_BITS
                    .into_iter()
                    .filter(|(bit, _)| attributes & bit != 0)
                    .map(|(_, pages)| pages);
                let mut shapes = 0usize;
                while let Some(child) = self.child(record.level) {
                    if child.tag == PAGE_DEFINITION && child.level == record.level + 1 {
                        self.body = page_body(child.data);
                    }
                    if child.tag == FOOTNOTE_SHAPE && child.level == record.level + 1 {
                        let mark = note_mark(child.data);
                        match shapes {
                            0 => self.note_marks.footnote = mark,
                            1 => self.note_marks.endnote = mark,
                            _ => {}
                        }
                        shapes = shapes.saturating_add(1);
                    }
                    if child.tag == LIST_HEADER
                        && child.level == record.level + 1
                        && let Some(pages) = kinds.next()
                    {
                        let paragraphs = self.list(child, depth.saturating_add(1));
                        self.master_page(pages, paragraphs);
                        continue;
                    }
                    self.skip_below(child.level);
                }
                None
            }
            COLUMN_DEFINITION => {
                if depth == 0 {
                    let count = (fields.u16() >> COLUMN_COUNT_SHIFT) & COLUMN_COUNT_MASK;
                    self.columns = Some(u32::from(count.max(1)));
                }
                None
            }
            TABLE_CONTROL => Some(Control::Table(self.table(record, depth))),
            SHAPE_CONTROL => Some(Control::Shape(self.shape_object(record, depth))),
            EQUATION => Some(self.equation(record, depth)),
            FOOTNOTE | ENDNOTE => {
                let note = if kind == FOOTNOTE {
                    NoteKind::Footnote
                } else {
                    NoteKind::Endnote
                };
                let paragraphs = self.first_list(record, depth);
                Some(Control::Note {
                    kind: note,
                    mark: self.note_marks.of(note),
                    paragraphs,
                })
            }
            HEADER | FOOTER => {
                let which = if kind == HEADER {
                    HeaderFooterKind::Header
                } else {
                    HeaderFooterKind::Footer
                };
                let pages = match fields.u32() & 3 {
                    1 => PageSet::Even,
                    2 => PageSet::Odd,
                    _ => PageSet::Both,
                };
                let paragraphs = self.first_list(record, depth);
                Some(Control::HeaderFooter {
                    kind: which,
                    pages,
                    paragraphs,
                })
            }
            PAGE_HIDING => {
                let flags = fields.u32();
                Some(Control::HidePage {
                    header: flags & 1 != 0,
                    footer: flags & 2 != 0,
                    master_page: flags & 4 != 0,
                })
            }
            HIDDEN_COMMENT => Some(Control::Hidden {
                paragraphs: self.first_list(record, depth),
            }),
            FORM => self.form(record),
            BOOKMARK => Some(Control::Bookmark(self.bookmark_name(record))),
            RUBY => {
                let base = fields.counted_utf16();
                let reading = fields.counted_utf16();
                Some(Control::Ruby { base, reading })
            }
            OVERLAP => Some(overlap(&mut fields)),
            AUTO_NUMBER => {
                let attributes = fields.u32();
                let number = u32::from(fields.u16());
                let counted = match attributes & 0xF {
                    0 => AutoNumberKind::Page,
                    1 => AutoNumberKind::Footnote,
                    2 => AutoNumberKind::Endnote,
                    3 => AutoNumberKind::Figure,
                    4 => AutoNumberKind::Table,
                    5 => AutoNumberKind::Equation,
                    _ => AutoNumberKind::Other,
                };
                Some(Control::AutoNumber {
                    kind: counted,
                    number,
                    char_shape: crate::source::NO_CHAR_SHAPE,
                })
            }
            other if other >> 24 == u32::from(b'%') => {
                let attributes = fields.u32();
                fields.skip(1);
                let command = fields.counted_utf16();
                let kind = match other {
                    HYPERLINK | CROSS_REFERENCE => FieldKind::Hyperlink {
                        target: crate::source::hyperlink_target(&command),
                    },
                    BOOKMARK_FIELD => FieldKind::Bookmark {
                        name: self.bookmark_name(record),
                    },
                    CLICK_HERE => FieldKind::ClickHere {
                        guide: (attributes & FIELD_FILLED == 0)
                            .then(|| crate::source::click_here_guide(&command)),
                    },
                    _ if command.starts_with(MEMO_COMMAND) => {
                        let (author, number) = crate::source::memo_command(&command);
                        FieldKind::Memo {
                            author,
                            number,
                            paragraphs: Vec::new(),
                        }
                    }
                    _ => FieldKind::Other(String::from_utf8_lossy(&other.to_be_bytes()).into()),
                };
                Some(Control::FieldBegin(Field { kind }))
            }
            _ => None,
        }
    }

    fn first_list(&mut self, control: Record<'a>, depth: usize) -> Vec<Paragraph> {
        while let Some(child) = self.child(control.level) {
            if child.tag == LIST_HEADER {
                return self.list(child, depth.saturating_add(1));
            }
            self.skip_below(child.level);
        }
        Vec::new()
    }

    fn table(&mut self, control: Record<'a>, depth: usize) -> Table {
        let mut table = Table {
            in_line: in_line(control.data),
            float: float(control.data),
            ..Table::default()
        };
        let mut seen_table = false;
        let mut padding = 0;
        while let Some(record) = self.child(control.level) {
            match record.tag {
                TABLE => {
                    let mut fields = Fields::new(record.data);
                    let attributes = fields.u32();
                    table.split = match attributes & TABLE_SPLIT_BITS {
                        0 => TableSplit::Never,
                        1 => TableSplit::Anywhere,
                        _ => TableSplit::BetweenRows,
                    };
                    table.repeats_header = attributes & TABLE_REPEATS_HEADER != 0;
                    table.rows = u32::from(fields.u16());
                    table.cols = u32::from(fields.u16());
                    fields.seek(TABLE_TOP_PADDING_AT);
                    padding = i32::from(fields.u16()).saturating_add(i32::from(fields.u16()));
                    seen_table = true;
                }
                LIST_HEADER if !seen_table => {
                    table.caption = self.caption(record, depth);
                    continue;
                }
                LIST_HEADER => {
                    let mut fields = Fields::new(record.data);
                    fields.seek(CELL_ATTRIBUTES_AT);
                    let attributes = fields.u32();
                    let header = attributes & HEADER_CELL != 0;
                    fields.seek(CELL_COLUMN_AT);
                    let col = u32::from(fields.u16());
                    let row = u32::from(fields.u16());
                    let col_span = u32::from(fields.u16()).max(1);
                    let row_span = u32::from(fields.u16()).max(1);
                    fields.skip(4);
                    let stored = fields.u32().cast_signed();
                    fields.seek(CELL_TOP_MARGIN_AT);
                    let own = i32::from(fields.u16()).saturating_add(i32::from(fields.u16()));
                    let margins = if attributes & OWN_MARGINS == 0 {
                        padding
                    } else {
                        own
                    };
                    let paragraphs = self.list(record, depth.saturating_add(1));
                    let height = Cell::laid_out(stored, margins, &paragraphs);
                    if self.budget.node::<Cell>(0) {
                        table.cells.push(Cell {
                            row,
                            col,
                            row_span,
                            col_span,
                            header,
                            height,
                            paragraphs,
                        });
                    }
                    continue;
                }
                _ => {}
            }
            self.skip_below(record.level);
        }
        table.cells.shrink_to_fit();
        table
    }

    fn caption(&mut self, header: Record<'a>, depth: usize) -> Caption {
        let mut fields = Fields::new(header.data);
        fields.seek(CAPTION_DIRECTION_AT);
        let side = match fields.u32() & 3 {
            0 => CaptionSide::Left,
            1 => CaptionSide::Right,
            2 => CaptionSide::Top,
            _ => CaptionSide::Bottom,
        };
        let paragraphs = self.list(header, depth.saturating_add(1));
        Caption { side, paragraphs }
    }

    fn shape_object(&mut self, control: Record<'a>, depth: usize) -> Shape {
        let description = common_description(control.data);
        let mut caption = Caption::default();
        let mut shape = Shape::default();
        while let Some(record) = self.child(control.level) {
            match record.tag {
                LIST_HEADER => {
                    caption = self.caption(record, depth);
                    continue;
                }
                SHAPE_COMPONENT => {
                    shape = self.shape_component(record, depth.saturating_add(1));
                }
                _ => {}
            }
            self.skip_below(record.level);
        }
        shape.description = description;
        shape.caption = caption;
        shape.in_line = in_line(control.data);
        shape.float = float(control.data);
        shape
    }

    fn shape_component(&mut self, component: Record<'a>, depth: usize) -> Shape {
        let kind = Fields::new(component.data).u32();
        let mut shape = Shape::default();
        let mut children = Vec::new();
        while let Some(record) = self.child(component.level) {
            match record.tag {
                LIST_HEADER if shape.paragraphs.is_empty() => {
                    shape.paragraphs = self.list(record, depth.saturating_add(1));
                    continue;
                }
                SHAPE_COMPONENT if kind == CONTAINER && depth < self.max_depth => {
                    let child = self.shape_component(record, depth.saturating_add(1));
                    if self.budget.node::<Shape>(child.description.capacity()) {
                        children.push(child);
                    }
                }
                SHAPE_COMPONENT_PICTURE if kind == PICTURE => {
                    let mut fields = Fields::new(record.data);
                    fields.seek(PICTURE_BIN_ITEM_AT);
                    let item = usize::from(fields.u16());
                    shape.kind = ShapeKind::Picture {
                        bin_item: item.checked_sub(1),
                    };
                }
                SHAPE_COMPONENT_TEXT_ART if kind == TEXT_ART => {
                    let mut fields = Fields::new(record.data);
                    fields.seek(TEXT_ART_TEXT_AT);
                    shape.paragraphs = self.text_art(&fields.counted_utf16());
                }
                SHAPE_COMPONENT_OLE if kind == OLE => {
                    let mut fields = Fields::new(record.data);
                    fields.seek(OLE_BIN_ITEM_AT);
                    let item = usize::from(fields.u16());
                    shape.kind = ShapeKind::Ole {
                        bin_item: item.checked_sub(1),
                    };
                }
                _ => {}
            }
            self.skip_below(record.level);
        }
        if kind == CONTAINER {
            shape.kind = ShapeKind::Group(children);
        }
        shape
    }

    fn text_art(&mut self, text: &str) -> Vec<Paragraph> {
        if text.trim().is_empty() || !self.budget.node::<Paragraph>(0) {
            return Vec::new();
        }
        let mut content = Vec::new();
        for (at, line) in crate::source::text_art_lines(text).enumerate() {
            crate::work::add(1);
            if at > 0 {
                self.push(&mut content, Inline::LineBreak);
            }
            if !line.is_empty() {
                let text = line.to_string();
                self.push(
                    &mut content,
                    Inline::Text {
                        text,
                        char_shape: crate::source::NO_CHAR_SHAPE,
                    },
                );
            }
        }
        vec![Paragraph {
            content,
            ..Paragraph::default()
        }]
    }

    fn equation(&mut self, control: Record<'a>, depth: usize) -> Control {
        let description = common_description(control.data);
        let mut script = String::new();
        let mut caption = Caption::default();
        while let Some(record) = self.child(control.level) {
            match record.tag {
                EQEDIT => {
                    let mut fields = Fields::new(record.data);
                    fields.skip(4);
                    script = fields.counted_utf16();
                }
                LIST_HEADER => {
                    caption = self.caption(record, depth);
                    continue;
                }
                _ => {}
            }
            self.skip_below(record.level);
        }
        Control::Equation {
            script,
            description,
            caption,
        }
    }

    fn form(&mut self, control: Record<'a>) -> Option<Control> {
        let mut found = None;
        while let Some(record) = self.child(control.level) {
            if record.tag == FORM_OBJECT && found.is_none() {
                let mut fields = Fields::new(record.data);
                let kind = fields.u32();
                fields.skip(8);
                let properties = fields.counted_utf16();
                found = Some(crate::hwp5::form::control(kind, &properties));
            }
            self.skip_below(record.level);
        }
        found.flatten()
    }

    fn bookmark_name(&mut self, control: Record<'a>) -> String {
        let mut name = String::new();
        while let Some(record) = self.child(control.level) {
            if name.is_empty()
                && record.tag == CTRL_DATA
                && let Some(found) = parameter_string(record.data)
            {
                name = found;
            }
            self.skip_below(record.level);
        }
        name
    }
}

fn embedded_id(units: &[[u8; 2]], position: usize) -> u32 {
    let unit = |at: usize| units.get(at).map_or(0, |pair| u16::from_le_bytes(*pair));
    let low = unit(position.saturating_add(1));
    let high = unit(position.saturating_add(2));
    u32::from(low) | (u32::from(high) << 16)
}

fn char_shape_runs(data: &[u8]) -> Vec<(u32, usize)> {
    let mut runs: Vec<(u32, usize)> = data
        .as_chunks::<8>()
        .0
        .iter()
        .map(|entry| {
            let start = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
            let shape = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]);
            (start, usize::try_from(shape).unwrap_or(usize::MAX))
        })
        .collect();
    runs.sort_by_key(|run| run.0);
    runs
}

fn in_line(data: &[u8]) -> bool {
    let mut fields = Fields::new(data);
    fields.skip(4);
    fields.u32() & 1 != 0
}

fn float(data: &[u8]) -> Option<Float> {
    let attributes = le::u32_at(data, 4)?;
    if attributes & 1 != 0 || (attributes >> 5) & 7 != 0 {
        return None;
    }
    let from = match (attributes >> 3) & 3 {
        0 => FloatEdge::Paper,
        1 => FloatEdge::Page,
        2 => FloatEdge::Paragraph,
        _ => return None,
    };
    Some(Float {
        from,
        offset: le::u32_at(data, 8)?.cast_signed(),
        height: le::u32_at(data, 20)?.cast_signed(),
    })
}

fn page_body(data: &[u8]) -> PageBody {
    let at = |offset: usize| le::u32_at(data, offset).unwrap_or(0).cast_signed();
    let landscape = le::u32_at(data, PAGE_ATTRIBUTES_AT).unwrap_or(0) & LANDSCAPE != 0;
    let paper = if landscape {
        at(PAPER_WIDTH_AT)
    } else {
        at(PAPER_HEIGHT_AT)
    };
    let top = at(PAGE_TOP_MARGIN_AT).saturating_add(at(PAGE_HEADER_MARGIN_AT));
    let bottom = at(PAGE_BOTTOM_MARGIN_AT).saturating_add(at(PAGE_FOOTER_MARGIN_AT));
    PageBody {
        top,
        height: paper.saturating_sub(top).saturating_sub(bottom),
    }
}

fn common_description(data: &[u8]) -> String {
    let mut fields = Fields::new(data);
    fields.seek(COMMON_DESCRIPTION_AT);
    fields.counted_utf16()
}

fn parameter_string(data: &[u8]) -> Option<String> {
    let mut fields = Fields::new(data);
    fields.skip(6);
    while fields.left() >= 4 {
        fields.skip(2);
        let kind = fields.u16();
        match kind {
            1 => return Some(fields.counted_utf16()),
            2 | 6 => fields.skip(1),
            3 | 7 => fields.skip(2),
            4 | 5 | 8 | 9 => fields.skip(4),
            _ => return None,
        }
    }
    None
}

fn note_mark(data: &[u8]) -> NoteMark {
    let mut fields = Fields::new(data);
    fields.skip(6);
    let mut character = || {
        char::from_u32(u32::from(fields.u16()))
            .filter(|c| *c != '\0' && !c.is_control())
            .map(String::from)
            .unwrap_or_default()
    };
    let prefix = character();
    let suffix = character();
    NoteMark { prefix, suffix }
}

fn overlap(fields: &mut Fields) -> Control {
    let stored = fields.counted_utf16();
    let (symbol, frame) = OVERLAP_FRAMES
        .get(usize::from(fields.u8()))
        .copied()
        .unwrap_or(('\u{3000}', Frame::Other));
    let text = match stored.strip_prefix(symbol) {
        Some(characters) => characters.to_string(),
        None => stored,
    };
    Control::Overlap { text, frame }
}

#[cfg(test)]
#[path = "body.test.rs"]
mod tests;

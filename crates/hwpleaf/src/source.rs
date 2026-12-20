use crate::budget::Budget;

/// A document as Hancom's model holds it, whichever file format it was read from.
///
/// Shapes, styles, numberings, bullets, and binary items are referred to by index, and nothing
/// here is Markdown: the conversion decides what a heading, a list, or a link is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Document {
    /// The names of the fonts for Hangul text, which a character shape refers to by index.
    pub(crate) faces: Vec<String>,
    /// The character shapes, which a run of text refers to by index.
    pub(crate) char_shapes: Vec<CharShape>,
    /// The paragraph shapes, which a paragraph refers to by index.
    pub(crate) para_shapes: Vec<ParaShape>,
    /// The styles, which a paragraph refers to by index.
    pub(crate) styles: Vec<Style>,
    /// The numberings that numbered paragraphs and outline headings count with.
    pub(crate) numberings: Vec<Numbering>,
    /// The bullets that bulleted paragraphs use.
    pub(crate) bullets: Vec<Bullet>,
    /// The binary items, such as the data of pictures.
    pub(crate) bin_items: Vec<BinItem>,
    /// The charts, which a chart shape or an OLE storage refers to by index.
    pub(crate) charts: Vec<Chart>,
    /// The sections in reading order.
    pub(crate) sections: Vec<Section>,
    /// The memos that HWP 5.0 keeps after the last section, which memo fields refer to by number.
    pub(crate) memos: Vec<Memo>,
    /// The master pages that sections refer to by index.
    pub(crate) master_pages: Vec<MasterPage>,
}

/// The text of a memo kept apart from the field it annotates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Memo {
    /// The index of the section that keeps it.
    pub(crate) section: usize,
    /// The number that its field gives.
    pub(crate) number: u32,
    /// Its content.
    pub(crate) paragraphs: Vec<Paragraph>,
}

/// How a run of text looks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CharShape {
    /// Bold.
    pub(crate) bold: bool,
    /// Italic.
    pub(crate) italic: bool,
    /// Underlined below the text.
    pub(crate) underline: bool,
    /// Struck through.
    pub(crate) strike: bool,
    /// Raised or lowered.
    pub(crate) vertical: Baseline,
    /// The index of the font for Hangul text in [`Document::faces`], if the file names one.
    pub(crate) face: Option<usize>,
    /// The symbol font whose byte codes the run's code points from U+F020 to U+F0FF hold.
    pub(crate) symbol_font: SymbolFont,
}

/// The symbol font whose byte codes a run's code points from U+F020 to U+F0FF hold, from the
/// first font of its character shape, in the order of the shape's language slots, that is a
/// symbol font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SymbolFont {
    /// Wingdings, which Hancom Office draws these code points with when no font of the shape is a
    /// symbol font.
    #[default]
    Wingdings,
    /// The Symbol font.
    Symbol,
    /// Another symbol font, such as Wingdings 2, Wingdings 3, or Webdings.
    Other,
}

impl SymbolFont {
    /// The symbol font that the font name `name` names, if it names one.
    pub(crate) fn named(name: &str) -> Option<Self> {
        let name = name.trim();
        if name.eq_ignore_ascii_case("Wingdings") {
            Some(Self::Wingdings)
        } else if name.eq_ignore_ascii_case("Symbol") {
            Some(Self::Symbol)
        } else if ["Wingdings 2", "Wingdings 3", "Webdings"]
            .iter()
            .any(|other| name.eq_ignore_ascii_case(other))
        {
            Some(Self::Other)
        } else {
            None
        }
    }
}

/// The frame drawn around characters laid over one another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Frame {
    /// No frame.
    #[default]
    None,
    /// A circle.
    Circle,
    /// A filled circle with the characters cut out of it.
    ReversedCircle,
    /// A square.
    Square,
    /// A filled square with the characters cut out of it.
    ReversedSquare,
    /// Another shape, such as a triangle or a rhombus.
    Other,
}

/// Where text sits relative to its baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Baseline {
    /// On the baseline.
    #[default]
    Normal,
    /// Raised.
    Superscript,
    /// Lowered.
    Subscript,
}

/// How a paragraph is laid out and what role its shape gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParaShape {
    /// What the shape makes of its paragraphs.
    pub(crate) heading: Heading,
    /// Whether a paragraph of this shape starts a page.
    pub(crate) page_break_before: bool,
}

/// What a paragraph shape makes of its paragraphs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Heading {
    /// Nothing: body text.
    #[default]
    None,
    /// An outline paragraph at a level from 0, counted by the section's outline numbering.
    Outline {
        /// The level, from 0.
        level: u8,
    },
    /// A numbered paragraph.
    Number {
        /// The index of its numbering, if it names one that exists.
        numbering: Option<usize>,
        /// The level, from 0.
        level: u8,
    },
    /// A bulleted paragraph.
    Bullet {
        /// The index of its bullet, if it names one that exists.
        bullet: Option<usize>,
        /// The level, from 0.
        level: u8,
    },
}

/// A named combination of a paragraph shape and a character shape.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Style {
    /// Its name in the language of the program that saved the file.
    pub(crate) name: String,
    /// Its English name.
    pub(crate) english_name: String,
    /// The index of its paragraph shape.
    pub(crate) para_shape: Option<usize>,
    /// The index of its character shape.
    pub(crate) char_shape: Option<usize>,
}

/// The way a numbering writes a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum NumberFormat {
    /// `1, 2, 3`.
    #[default]
    Digit,
    /// Circled digits.
    CircledDigit,
    /// `I, II, III`.
    UpperRoman,
    /// `i, ii, iii`.
    LowerRoman,
    /// `A, B, C`.
    UpperLatin,
    /// `a, b, c`.
    LowerLatin,
    /// Circled `A, B, C`.
    CircledUpperLatin,
    /// Circled `a, b, c`.
    CircledLowerLatin,
    /// Hangul syllables in the order of the alphabet.
    HangulSyllable,
    /// Circled Hangul syllables.
    CircledHangulSyllable,
    /// Hangul consonants in the order of the alphabet.
    HangulJamo,
    /// Circled Hangul consonants.
    CircledHangulJamo,
    /// Hangul numerals.
    HangulNumeral,
    /// Chinese numerals.
    Ideograph,
    /// Circled Chinese numerals.
    CircledIdeograph,
}

/// The character shape of text that no character shape of the document styles, such as the
/// text of text art, which draws in its own font.
pub(crate) const NO_CHAR_SHAPE: usize = usize::MAX;
const TEXT_ART_BREAK: &str = "\u{240D}\u{240A}";
const NUMBER_FORMATS: [(u32, &str, NumberFormat); 14] = [
    (1, "CIRCLED_DIGIT", NumberFormat::CircledDigit),
    (2, "ROMAN_CAPITAL", NumberFormat::UpperRoman),
    (3, "ROMAN_SMALL", NumberFormat::LowerRoman),
    (4, "LATIN_CAPITAL", NumberFormat::UpperLatin),
    (5, "LATIN_SMALL", NumberFormat::LowerLatin),
    (6, "CIRCLED_LATIN_CAPITAL", NumberFormat::CircledUpperLatin),
    (7, "CIRCLED_LATIN_SMALL", NumberFormat::CircledLowerLatin),
    (8, "HANGUL_SYLLABLE", NumberFormat::HangulSyllable),
    (
        9,
        "CIRCLED_HANGUL_SYLLABLE",
        NumberFormat::CircledHangulSyllable,
    ),
    (10, "HANGUL_JAMO", NumberFormat::HangulJamo),
    (11, "CIRCLED_HANGUL_JAMO", NumberFormat::CircledHangulJamo),
    (12, "HANGUL_PHONETIC", NumberFormat::HangulNumeral),
    (13, "IDEOGRAPH", NumberFormat::Ideograph),
    (14, "CIRCLED_IDEOGRAPH", NumberFormat::CircledIdeograph),
];

impl NumberFormat {
    /// The format of a HWP numbering code, [`NumberFormat::Digit`] for any other.
    pub(crate) fn from_code(code: u32) -> Self {
        NUMBER_FORMATS
            .iter()
            .find(|(known, _, _)| *known == code)
            .map_or(Self::Digit, |(_, _, format)| *format)
    }

    /// The format of a HWPX `numFormat` name, [`NumberFormat::Digit`] for any other.
    pub(crate) fn from_name(name: &str) -> Self {
        NUMBER_FORMATS
            .iter()
            .find(|(_, known, _)| *known == name)
            .map_or(Self::Digit, |(_, _, format)| *format)
    }
}

/// One level of a [`Numbering`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NumberLevel {
    /// The text of the label, where `^1` to `^7` stand for the numbers of the levels and the
    /// capital `^N` for the number of the level itself.
    pub(crate) format: String,
    /// How the level writes its number.
    pub(crate) number: NumberFormat,
    /// The number the level starts at.
    pub(crate) start: u32,
}

/// A way of numbering paragraphs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Numbering {
    /// The levels from the top.
    pub(crate) levels: Vec<NumberLevel>,
}

/// A bullet that marks paragraphs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bullet {
    /// The character of the bullet.
    pub(crate) character: char,
}

/// A binary item, as the file holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BinItem {
    /// A file outside the document, by its path.
    Link {
        /// The path.
        path: String,
    },
    /// Data inside the document.
    Embedded {
        /// Where the file holds the data, which is also the target of a picture that shows it.
        path: String,
    },
    /// An OLE storage inside the document.
    Storage {
        /// Where the file holds the storage.
        path: String,
        /// The index of the chart it holds, when it holds one this crate reads.
        chart: Option<usize>,
    },
}

/// A chart, as the data cached in it holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Chart {
    /// Its title, or empty.
    pub(crate) title: String,
    /// The title of the axis that its categories run along, or empty.
    pub(crate) across: String,
    /// Its series in plot order.
    pub(crate) series: Vec<ChartSeries>,
    /// The titles of its other shown axes, in the order they are written after it.
    pub(crate) axes: Vec<(ChartAxis, String)>,
}

/// One series of a chart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChartSeries {
    /// Its cached name, or empty.
    pub(crate) name: String,
    /// The category labels by point index.
    pub(crate) categories: Vec<(u64, String)>,
    /// The values by point index.
    pub(crate) values: Vec<(u64, String)>,
}

/// The kind of a chart axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChartAxis {
    /// An axis of categories or dates.
    Category,
    /// An axis of values.
    Value,
    /// The depth axis of series.
    Series,
}

/// A section of the body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Section {
    /// The paragraphs in reading order.
    pub(crate) paragraphs: Vec<Paragraph>,
    /// The index of the numbering that outline paragraphs count with.
    pub(crate) outline_numbering: Option<usize>,
    /// The number of the section's first page, when it sets one.
    pub(crate) page_start: Option<u32>,
    /// The indexes in [`Document::master_pages`] of the master pages that the section's pages
    /// show behind their body.
    pub(crate) master_pages: Vec<usize>,
    /// Where its pages' body sits on the paper, or zeros when the file gives no page layout.
    pub(crate) body: PageBody,
}

/// Where the body of a page sits on the paper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PageBody {
    /// How far below the top of the paper the body starts.
    pub(crate) top: i32,
    /// How tall the body is.
    pub(crate) height: i32,
}

/// A master page: content that the pages of a section it applies to show behind the body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MasterPage {
    /// The pages it applies to.
    pub(crate) pages: MasterPages,
    /// Its content.
    pub(crate) paragraphs: Vec<Paragraph>,
}

/// The pages of a section that a master page applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MasterPages {
    /// Every page.
    Both,
    /// Pages with an even number.
    Even,
    /// Pages with an odd number.
    Odd,
    /// The last page of the section, in place of the others.
    Last,
    /// The page of the section with this number, counted from 1, in place of the others.
    Page(u32),
}

/// A paragraph.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Paragraph {
    /// The index of its paragraph shape.
    pub(crate) para_shape: usize,
    /// The index of its style.
    pub(crate) style: usize,
    /// The instance id that links of the form `?#id` point at, or 0 when the file gives none.
    pub(crate) id: u32,
    /// Whether the paragraph starts a page.
    pub(crate) page_break: bool,
    /// Whether the paragraph starts a column.
    pub(crate) column_break: bool,
    /// What its first line starts, as the program that saved the file laid the page out.
    pub(crate) first_line: Option<LineStart>,
    /// What its later lines start, in order, leaving out the lines that start nothing.
    pub(crate) later_lines: Vec<LineStart>,
    /// The number of lines the program that saved the file laid it out on, or 0 when the file
    /// gives no layout.
    pub(crate) lines: usize,
    /// The vertical position of its first line below the top of the page's body, as the
    /// program that saved the file laid it out, when the file gives one.
    pub(crate) top: Option<i32>,
    /// Where its lines sit in the list that holds it, as the program that saved the file laid
    /// it out.
    pub(crate) extent: Extent,
    /// The number of columns of the column definition that the paragraph holds.
    pub(crate) columns: Option<u32>,
    /// Its content in reading order.
    pub(crate) content: Vec<Inline>,
}

impl Control {
    /// Gives a control that shows text, such as a counted number, the character shape at the
    /// point where it is placed.
    pub(crate) fn placed_in(&mut self, shape: usize) {
        if let Self::AutoNumber { char_shape, .. } = self {
            *char_shape = shape;
        }
    }
}

/// A piece of the content of a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Inline {
    /// A run of text in one character shape.
    Text {
        /// The text.
        text: String,
        /// The index of the character shape.
        char_shape: usize,
    },
    /// A line break inside the paragraph.
    LineBreak,
    /// A tab.
    Tab,
    /// An object anchored at this point.
    Control(Box<Control>),
}

/// An object anchored in a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Control {
    /// A table.
    Table(Table),
    /// A drawing object, picture, or group.
    Shape(Shape),
    /// An equation, as its Hancom script.
    Equation {
        /// The script.
        script: String,
        /// The alternative text, or empty.
        description: String,
        /// Its caption.
        caption: Caption,
    },
    /// A footnote or an endnote.
    Note {
        /// Which of the two.
        kind: NoteKind,
        /// The characters printed around its number.
        mark: NoteMark,
        /// Its content.
        paragraphs: Vec<Paragraph>,
    },
    /// A header or a footer.
    HeaderFooter {
        /// Which of the two.
        kind: HeaderFooterKind,
        /// The pages it applies to.
        pages: PageSet,
        /// Its content.
        paragraphs: Vec<Paragraph>,
    },
    /// The start of a field, whose content runs to the matching [`Control::FieldEnd`].
    FieldBegin(Field),
    /// The end of the innermost open field.
    FieldEnd,
    /// A bookmark.
    Bookmark(String),
    /// A number that the program counts, such as the number of a footnote.
    AutoNumber {
        /// What it counts.
        kind: AutoNumberKind,
        /// The number it showed when the file was saved.
        number: u32,
        /// The index of the character shape it shows in, or [`NO_CHAR_SHAPE`] until it is placed.
        char_shape: usize,
    },
    /// Text with a reading guide beside it, such as furigana.
    Ruby {
        /// The text the guide annotates.
        base: String,
        /// The guide.
        reading: String,
    },
    /// Characters laid over one another in a single cell.
    Overlap {
        /// The characters, without the frame symbol a reader may store before them.
        text: String,
        /// The frame drawn around them.
        frame: Frame,
    },
    /// A hiding of the header or the footer on the page that holds it.
    HidePage {
        /// Whether the header is hidden.
        header: bool,
        /// Whether the footer is hidden.
        footer: bool,
        /// Whether the master page is hidden.
        master_page: bool,
    },
    /// A hidden comment.
    Hidden {
        /// Its content.
        paragraphs: Vec<Paragraph>,
    },
    /// A form control, such as a button, a check box, a radio button, an edit box, or a combo
    /// box, by what it shows.
    Form {
        /// Whether a check box or radio button is checked, and `None` for any other control.
        checked: Option<bool>,
        /// The caption of a button, check box, or radio button, and the text of an edit box or a
        /// combo box.
        text: String,
    },
}

impl Inline {
    /// The heap bytes this piece owns: its text, or the box of its control and the strings the
    /// control owns.
    pub(crate) fn heap(&self) -> usize {
        match self {
            Self::Text { text, .. } => text.capacity(),
            Self::Control(control) => size_of::<Control>().saturating_add(control.heap()),
            Self::LineBreak | Self::Tab => 0,
        }
    }
}

impl Control {
    /// The bytes of the strings this control owns, not counting the paragraphs inside it, which
    /// are counted where they are made.
    pub(crate) fn heap(&self) -> usize {
        match self {
            Self::Shape(shape) => shape.description.capacity(),
            Self::Equation {
                script,
                description,
                ..
            } => script.capacity().saturating_add(description.capacity()),
            Self::Bookmark(name) | Self::Overlap { text: name, .. } => name.capacity(),
            Self::Form { text, .. } => text.capacity(),
            Self::Ruby { base, reading } => base.capacity().saturating_add(reading.capacity()),
            Self::FieldBegin(field) => match &field.kind {
                FieldKind::Hyperlink { target } => target.capacity(),
                FieldKind::Other(code) => code.capacity(),
                FieldKind::Bookmark { name } => name.capacity(),
                FieldKind::ClickHere { guide } => guide.as_ref().map_or(0, String::capacity),
                FieldKind::Memo { author, .. } => author.capacity(),
            },
            Self::Table(_)
            | Self::Note { .. }
            | Self::HeaderFooter { .. }
            | Self::FieldEnd
            | Self::AutoNumber { .. }
            | Self::HidePage { .. }
            | Self::Hidden { .. } => 0,
        }
    }
}

/// Footnote or endnote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoteKind {
    /// A note at the foot of a page.
    Footnote,
    /// A note at the end of the document or section.
    Endnote,
}

/// The characters a section prints before and after the number of a note, such as `)` in
/// `1)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NoteMark {
    /// Printed before the number.
    pub(crate) prefix: String,
    /// Printed after the number.
    pub(crate) suffix: String,
}

/// The note marks of a section, one for footnotes and one for endnotes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NoteMarks {
    /// Around footnote numbers.
    pub(crate) footnote: NoteMark,
    /// Around endnote numbers.
    pub(crate) endnote: NoteMark,
}

impl NoteMarks {
    /// The mark around the numbers of notes of `kind`.
    pub(crate) fn of(&self, kind: NoteKind) -> NoteMark {
        match kind {
            NoteKind::Footnote => self.footnote.clone(),
            NoteKind::Endnote => self.endnote.clone(),
        }
    }
}

/// Header or footer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeaderFooterKind {
    /// At the top of pages.
    Header,
    /// At the bottom of pages.
    Footer,
}

/// The pages a header or footer applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PageSet {
    /// Every page.
    Both,
    /// Pages with an even number.
    Even,
    /// Pages with an odd number.
    Odd,
}

/// What an automatic number counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AutoNumberKind {
    /// Pages.
    Page,
    /// Footnotes.
    Footnote,
    /// Endnotes.
    Endnote,
    /// Figures.
    Figure,
    /// Tables.
    Table,
    /// Equations.
    Equation,
    /// Anything else.
    Other,
}

/// A field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Field {
    /// What kind of field.
    pub(crate) kind: FieldKind,
}

/// What a field is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FieldKind {
    /// A link to a web address, a file, a bookmark (the target starts with `#`), or a paragraph
    /// by its instance id (the target starts with `?#`), which a cross reference also makes.
    Hyperlink {
        /// Where the link goes.
        target: String,
    },
    /// A place to fill in text.
    ClickHere {
        /// The guide text that the field shows in place of its content, kept only while the
        /// file marks the field as never filled in.
        guide: Option<String>,
    },
    /// A memo the author attached to the field's content.
    Memo {
        /// Who wrote it, or empty.
        author: String,
        /// The number that ties it to text kept apart, as HWP 5.0 keeps it, when its command
        /// gives one.
        number: Option<u32>,
        /// Its content, when the field itself holds it, as HWPX does.
        paragraphs: Vec<Paragraph>,
    },
    /// A bookmark that covers the field's content, which a link of the form `?name` targets.
    Bookmark {
        /// Its name.
        name: String,
    },
    /// Any other field, by its four-letter code.
    Other(String),
}

/// A table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Table {
    /// The number of rows.
    pub(crate) rows: u32,
    /// The number of columns.
    pub(crate) cols: u32,
    /// The cells in file order. A merged cell is listed once.
    pub(crate) cells: Vec<Cell>,
    /// The caption, or empty.
    pub(crate) caption: Caption,
    /// Whether the table sits in its line as a character does.
    pub(crate) in_line: bool,
    /// Where its top is when it floats over the text, set down from an edge.
    pub(crate) float: Option<Float>,
    /// How it may be split where a page ends.
    pub(crate) split: TableSplit,
    /// Whether its leading header rows are repeated atop each page it continues on.
    pub(crate) repeats_header: bool,
}

/// How a table may be split where a page ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TableSplit {
    /// It is never split.
    #[default]
    Never,
    /// It is split only between rows.
    BetweenRows,
    /// It is split anywhere, within a row too.
    Anywhere,
}

/// Where an object that floats over the text has its top, set down from an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Float {
    /// The edge it is set down from.
    pub(crate) from: FloatEdge,
    /// How far below that edge its top is.
    pub(crate) offset: i32,
    /// Its height.
    pub(crate) height: i32,
}

/// The edge a floating object is set down from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FloatEdge {
    /// The top of the paper.
    Paper,
    /// The top of the page's body.
    Page,
    /// The top of the paragraph that holds it.
    Paragraph,
}

impl Float {
    /// Whether it ends above the first line of the paragraph that holds it, when that line is
    /// `line` below the top of the page's body and the body starts `body_top` below the top of
    /// the paper. One the file gives no height is never above.
    pub(crate) fn above(self, line: i32, body_top: i32) -> bool {
        let bottom = self.offset.saturating_add(self.height);
        self.height > 0
            && match self.from {
                FloatEdge::Paper => bottom <= line.saturating_add(body_top),
                FloatEdge::Page => bottom <= line,
                FloatEdge::Paragraph => bottom <= 0,
            }
    }
}

/// A cell of a table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cell {
    /// The row of its first grid slot.
    pub(crate) row: u32,
    /// The column of its first grid slot.
    pub(crate) col: u32,
    /// The rows it spans, at least 1.
    pub(crate) row_span: u32,
    /// The columns it spans, at least 1.
    pub(crate) col_span: u32,
    /// Whether the file marks it as a header cell, repeated atop each page the table spans.
    pub(crate) header: bool,
    /// Its height as the program that saved the file laid it out, or 0 when the file gives none.
    pub(crate) height: i32,
    /// Its content.
    pub(crate) paragraphs: Vec<Paragraph>,
}

impl Cell {
    /// The height the cell takes on the pages it runs over: the height the file gives, or the
    /// height of its laid-out lines on each page, summed, and its top and bottom margins when
    /// those reach lower.
    pub(crate) fn laid_out(stored: i32, margins: i32, paragraphs: &[Paragraph]) -> i32 {
        let mut done = 0i32;
        let mut open = 0i32;
        let mut last: Option<i32> = None;
        for extent in paragraphs.iter().map(|paragraph| &paragraph.extent) {
            if extent.lines == 0 {
                continue;
            }
            if last.is_some_and(|last| extent.first < last) {
                done = done.saturating_add(open);
                open = 0;
            }
            open = open.max(extent.first_part);
            for part in &extent.later_parts {
                done = done.saturating_add(open);
                open = *part;
            }
            last = Some(extent.last);
        }
        let lines = done.saturating_add(open);
        if lines <= 0 {
            return stored.max(0);
        }
        stored.max(lines.saturating_add(margins.max(0)))
    }
}

/// Where a paragraph's lines sit in the list that holds it, as the program that saved the file
/// laid them out, where a line higher than the line before it starts the next page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Extent {
    /// The number of its lines, or 0 when the file gives no layout.
    pub(crate) lines: u32,
    /// The vertical position of its first line.
    pub(crate) first: i32,
    /// The vertical position of its last line.
    pub(crate) last: i32,
    /// The lowest edge of its lines on the page its first line is on.
    pub(crate) first_part: i32,
    /// The lowest edge of its lines on each later page they run over, in order.
    pub(crate) later_parts: Vec<i32>,
}

impl Extent {
    /// Reads the lines of a paragraph, each as its vertical position and its height.
    pub(crate) fn read(lines: impl IntoIterator<Item = (i32, i32)>, budget: &mut Budget) -> Self {
        let mut extent = Self::default();
        let mut part = 0i32;
        for (vertical, height) in lines {
            let bottom = vertical.saturating_add(height.max(0)).max(0);
            if extent.lines == 0 {
                extent.first = vertical;
            } else if vertical < extent.last {
                if budget.bytes(size_of::<i32>()) {
                    extent.later_parts.push(0);
                }
                part = 0;
            }
            part = part.max(bottom);
            match extent.later_parts.last_mut() {
                Some(later) => *later = part,
                None => extent.first_part = part,
            }
            extent.last = vertical;
            extent.lines = extent.lines.saturating_add(1);
        }
        extent.later_parts.shrink_to_fit();
        extent
    }
}

/// The caption of a table or a shape.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Caption {
    /// Where the caption sits relative to the object.
    pub(crate) side: CaptionSide,
    /// The text of the caption.
    pub(crate) paragraphs: Vec<Paragraph>,
}

/// Where a caption sits relative to its object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CaptionSide {
    /// Left of the object.
    Left,
    /// Right of the object.
    Right,
    /// Above the object.
    Top,
    /// Below the object.
    #[default]
    Bottom,
}

/// A drawing object, a picture, or a group of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shape {
    /// What it is.
    pub(crate) kind: ShapeKind,
    /// The text written inside it, as in a text box.
    pub(crate) paragraphs: Vec<Paragraph>,
    /// The description the author gave it, or empty.
    pub(crate) description: String,
    /// Its caption.
    pub(crate) caption: Caption,
    /// Whether the shape sits in its line as a character does.
    pub(crate) in_line: bool,
    /// Where its top is when it floats over the text, set down from an edge.
    pub(crate) float: Option<Float>,
}

/// What a shape is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ShapeKind {
    /// A picture.
    Picture {
        /// The index of its binary item, if the file names one that exists.
        bin_item: Option<usize>,
    },
    /// A group of shapes.
    Group(Vec<Shape>),
    /// A chart.
    Chart {
        /// The index of the chart, if the file holds one that was read.
        chart: Option<usize>,
    },
    /// An OLE object, which may hold a chart.
    Ole {
        /// The index of its binary item, if the file names one that exists.
        bin_item: Option<usize>,
    },
    /// Any other drawing object.
    #[default]
    Other,
}

/// The target of a hyperlink field from its command.
///
/// The command is `address`, optionally `|` and a qualifier, then `;` and numeric flags, such as
/// `www.example.org|-;1;0;0` or `https\://x.org;1;0;0;`. A backslash escapes the character after
/// it, so an escaped `|` or `;` belongs to the address. The qualifier is not part of the address
/// and is not kept.
pub(crate) fn hyperlink_target(command: &str) -> String {
    let mut address = String::new();
    let mut in_qualifier = false;
    let mut characters = command.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                let escaped = characters.next();
                if !in_qualifier {
                    address.extend(escaped);
                }
            }
            ';' => break,
            '|' => in_qualifier = true,
            other if !in_qualifier => address.push(other),
            _ => {}
        }
    }
    address.trim().to_string()
}

/// The guide text of a click-here field command: the `Direction` value of a `Clickhere:set:`
/// command, such as `Clickhere:set:45:Direction:wstring:3:안건명 HelpState:wstring:0:`, where the
/// number before the text counts its UTF-16 units, or else the text before the first semicolon of
/// an older command, such as `계급;발신명의자 계급;`, where a backslash escapes the character
/// after it.
pub(crate) fn click_here_guide(command: &str) -> String {
    if let Some(at) = command.find(DIRECTION) {
        let rest = &command[at + DIRECTION.len()..];
        let Some((length, text)) = rest.split_once(':') else {
            return String::new();
        };
        let mut units = length.trim().parse::<usize>().unwrap_or(0);
        let mut guide = String::new();
        for character in text.chars() {
            let Some(left) = units.checked_sub(character.len_utf16()) else {
                break;
            };
            units = left;
            guide.push(character);
        }
        return guide;
    }
    let mut guide = String::new();
    let mut characters = command.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => guide.extend(characters.next()),
            ';' => break,
            other => guide.push(other),
        }
    }
    guide
}

const DIRECTION: &str = "Direction:wstring:";

/// The flag of a line segment that starts a page.
pub(crate) const FIRST_LINE_OF_PAGE: u32 = 1;

/// The flag of a line segment that starts a column.
pub(crate) const FIRST_LINE_OF_COLUMN: u32 = 1 << 1;

/// The most columns a column definition holds, as the 8 bits of the HWP 5.0 count allow.
pub(crate) const MAX_COLUMNS: u32 = 255;

/// What a line of the body starts, as the program that saved the file laid the page out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineStart {
    /// The line is flagged as the first line of a page.
    Page,
    /// The line is flagged as the first line of a column.
    Column,
    /// The line sits higher than the line before it, so it starts a column or a page, which the
    /// columns of the page tell apart.
    Higher,
}

/// The vertical position of the last body line of a section read so far.
#[derive(Debug, Default)]
pub(crate) struct LinePositions {
    last: Option<i32>,
}

impl LinePositions {
    /// Reads the lines of a body paragraph, each as its vertical position, when the file gives
    /// one, and its flags, into the paragraph's first line and later lines.
    pub(crate) fn lay_out(
        &mut self,
        paragraph: &mut Paragraph,
        lines: impl IntoIterator<Item = (Option<i32>, u32)>,
        budget: &mut Budget,
    ) {
        for (index, (vertical, flags)) in lines.into_iter().enumerate() {
            paragraph.lines = index.saturating_add(1);
            let start = self.start(vertical, flags);
            if index == 0 {
                paragraph.top = vertical;
                paragraph.first_line = start;
            } else if let Some(start) = start
                && budget.bytes(size_of::<LineStart>())
            {
                paragraph.later_lines.push(start);
            }
        }
    }

    fn start(&mut self, vertical: Option<i32>, flags: u32) -> Option<LineStart> {
        let last = match vertical {
            Some(vertical) => self.last.replace(vertical),
            None => None,
        };
        if flags & FIRST_LINE_OF_PAGE != 0 {
            Some(LineStart::Page)
        } else if flags & FIRST_LINE_OF_COLUMN != 0 {
            Some(LineStart::Column)
        } else {
            last.zip(vertical)
                .is_some_and(|(last, vertical)| vertical < last)
                .then_some(LineStart::Higher)
        }
    }
}

/// Whether a character is a Unicode noncharacter, which carries no text by definition.
pub(crate) fn is_noncharacter(character: char) -> bool {
    let code = u32::from(character);
    (0xFDD0..=0xFDEF).contains(&code) || code & 0xFFFE == 0xFFFE
}

/// The text without the characters `unwanted` picks, borrowed when it holds none.
pub(crate) fn without(text: &str, unwanted: impl Fn(char) -> bool) -> std::borrow::Cow<'_, str> {
    if text.contains(&unwanted) {
        std::borrow::Cow::Owned(text.chars().filter(|c| !unwanted(*c)).collect())
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// The text without its noncharacters.
pub(crate) fn without_noncharacters(text: &str) -> std::borrow::Cow<'_, str> {
    without(text, is_noncharacter)
}

/// Whether an OLE object somewhere in the sections, in a table, a note, a text box, or a group
/// too, refers to each of the first `items` binary items.
pub(crate) fn ole_references(sections: &[Section], items: usize) -> Vec<bool> {
    let mut used = vec![false; items];
    let mut lists: Vec<&[Paragraph]> = sections
        .iter()
        .map(|section| section.paragraphs.as_slice())
        .collect();
    let mut shapes: Vec<&Shape> = Vec::new();
    loop {
        if let Some(shape) = shapes.pop() {
            crate::work::add(1);
            lists.push(&shape.paragraphs);
            lists.push(&shape.caption.paragraphs);
            match &shape.kind {
                ShapeKind::Ole {
                    bin_item: Some(item),
                } => {
                    if let Some(slot) = used.get_mut(*item) {
                        *slot = true;
                    }
                }
                ShapeKind::Group(children) => shapes.extend(children),
                _ => {}
            }
            continue;
        }
        let Some(list) = lists.pop() else {
            break;
        };
        for inline in list.iter().flat_map(|paragraph| &paragraph.content) {
            crate::work::add(1);
            let Inline::Control(control) = inline else {
                continue;
            };
            match control.as_ref() {
                Control::Table(table) => {
                    lists.push(&table.caption.paragraphs);
                    lists.extend(table.cells.iter().map(|cell| cell.paragraphs.as_slice()));
                }
                Control::Shape(shape) => shapes.push(shape),
                Control::Equation { caption, .. } => lists.push(&caption.paragraphs),
                Control::Note { paragraphs, .. }
                | Control::HeaderFooter { paragraphs, .. }
                | Control::Hidden { paragraphs } => lists.push(paragraphs),
                _ => {}
            }
        }
    }
    used
}

/// The lines of a text art's text, which Hancom breaks with a carriage return and a line feed,
/// or, in HWPX, with the control pictures of the two.
pub(crate) fn text_art_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(TEXT_ART_BREAK)
        .flat_map(|piece| piece.split('\n'))
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

/// The author and the number of a memo field from its command, such as
/// `MEMO/65535/1/3778516224/30984381/user/\;;`, where the third part is the number and the sixth
/// the author, with no number when the third part is not one.
pub(crate) fn memo_command(command: &str) -> (String, Option<u32>) {
    let mut parts = command.split('/');
    let number = parts.nth(2).and_then(|part| part.parse().ok());
    let author = parts.nth(2).unwrap_or_default().to_string();
    (author, number)
}

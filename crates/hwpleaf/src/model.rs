/// The Markdown model of a document: the blocks of its body, then its notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Document {
    /// The body in reading order.
    pub(crate) blocks: Vec<Block>,
    /// The footnotes and endnotes that the body refers to, in the order of their first reference.
    pub(crate) notes: Vec<Note>,
}

/// A block of the body, a table cell, or a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    /// A paragraph, heading, or list item.
    Paragraph(Paragraph),
    /// A table.
    Table(Table),
    /// The start of a new page, where the file records one. It starts a page only when the page
    /// before it has content.
    PageBreak,
}

/// A paragraph and the role its shape gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Paragraph {
    /// What the paragraph is.
    pub(crate) role: Role,
    /// Its content.
    pub(crate) inlines: Vec<Inline>,
}

/// What a paragraph is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Body text.
    Body,
    /// A heading of level 1 to 6.
    Heading {
        /// The level, 1 for the top.
        level: u8,
        /// The label the outline numbering shows before it, such as `1.` or `\u{AC00}.`.
        label: Option<String>,
    },
    /// An item of a list, at a depth that counts from 0.
    ListItem {
        /// The nesting depth, 0 for the outermost list.
        depth: u8,
        /// The marker before the item.
        marker: Marker,
    },
}

/// The marker before a list item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Marker {
    /// A bullet.
    Bullet,
    /// A plain decimal number followed by a period, such as `3.`.
    Number(u32),
    /// Any other label, such as `(a)`, `iv.`, or `1.2.`.
    Label(String),
}

/// A table, row by row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Table {
    /// The rows from the top.
    pub(crate) rows: Vec<Row>,
}

/// A table row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Row {
    /// The cells that start in this row, in grid order from the left. A grid slot that a cell
    /// from a row above covers through [`Cell::rows`] has no cell in this row.
    pub(crate) cells: Vec<Cell>,
}

/// A table cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cell {
    /// The content, shown in every grid slot the cell covers.
    pub(crate) blocks: Vec<Block>,
    /// The grid columns the cell spans from its own first slot, at least 1, like HTML `colspan`.
    pub(crate) columns: u32,
    /// The rows the cell spans from the row that holds it, at least 1, like HTML `rowspan`.
    pub(crate) rows: u32,
}

/// Inline content of a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Inline {
    /// A run of text in one style.
    Text {
        /// The text.
        text: String,
        /// Its emphasis.
        style: TextStyle,
    },
    /// A hyperlink to a URL or, for a target that starts with `#`, a bookmark.
    Link {
        /// The target.
        target: String,
        /// The linked content.
        inlines: Vec<Inline>,
    },
    /// The start of a bookmark that a link in the document points to.
    Anchor(String),
    /// Text with a reading guide above it, such as furigana.
    Ruby {
        /// The text the guide annotates.
        base: String,
        /// The guide.
        reading: String,
    },
    /// A line break inside the paragraph.
    LineBreak,
    /// A reference to the note at this index of [`Document::notes`].
    NoteRef(usize),
    /// An equation as LaTeX.
    Math {
        /// The LaTeX, without delimiters.
        latex: String,
        /// Whether it stands on its own lines, which it may only when it is all its paragraph holds.
        display: bool,
    },
    /// A picture, by its alternative text.
    Image {
        /// The alternative text, or empty.
        alt: String,
        /// Where its picture is, such as `BinData/BIN0001.png`, or `None` when the file has none.
        target: Option<String>,
    },
}

/// The emphasis of a run of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TextStyle {
    /// Bold.
    pub(crate) bold: bool,
    /// Italic.
    pub(crate) italic: bool,
    /// Struck through.
    pub(crate) strike: bool,
    /// Underlined, other than a link's own underline.
    pub(crate) underline: bool,
    /// Raised or lowered.
    pub(crate) vertical: Vertical,
    /// Inline code.
    pub(crate) code: bool,
}

/// Where a run sits relative to the baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Vertical {
    /// On the baseline.
    #[default]
    Baseline,
    /// Raised.
    Superscript,
    /// Lowered.
    Subscript,
}

/// A footnote or endnote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Note {
    /// Its content.
    pub(crate) blocks: Vec<Block>,
}

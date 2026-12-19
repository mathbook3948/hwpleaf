/// The Markdown model of a document: the blocks of its body, then its notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Document {
    /// The body in reading order.
    pub(crate) blocks: Vec<Block>,
    /// The footnotes and endnotes that the body refers to, in the order of their first reference.
    pub(crate) notes: Vec<Note>,
    /// The memos and hidden comments that the body refers to, in the order of their first
    /// reference, each opening with its author when it names one.
    pub(crate) comments: Vec<Note>,
    /// The headers and footers that [`Block::Running`] refers to.
    pub(crate) running: Vec<Running>,
}

/// The content of a header or a footer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Running {
    /// Its content.
    pub(crate) blocks: Vec<Block>,
    /// Whether it shows the number of the page it is on.
    pub(crate) numbered: bool,
}

/// Which of the two a running text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunningKind {
    /// At the top of pages.
    Header,
    /// At the bottom of pages.
    Footer,
}

/// The pages a running text applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pages {
    /// Every page.
    Both,
    /// Even pages.
    Even,
    /// Odd pages.
    Odd,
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
    /// The start of a page inside the paragraph before it, which counts as a page even when
    /// nothing of the page is written after it.
    PageWithin,
    /// From the page that holds it on, the header or footer at this index of
    /// [`Document::running`] shows on the pages it applies to.
    Running {
        /// Header or footer.
        kind: RunningKind,
        /// The pages it applies to.
        pages: Pages,
        /// Its index in [`Document::running`].
        index: usize,
    },
    /// The header, the footer, the master page, or some of them are hidden on the page that
    /// holds this.
    Hide {
        /// Whether the header is hidden.
        header: bool,
        /// Whether the footer is hidden.
        footer: bool,
        /// Whether the master page is hidden.
        master_page: bool,
    },
    /// From here, a new section's pages show these master pages of [`Document::running`] behind
    /// their body, in place of the ones before.
    MasterPages(MasterPages),
}

/// The master pages of a section, as indexes in [`Document::running`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MasterPages {
    /// The one for pages with an even number.
    pub(crate) even: Option<usize>,
    /// The one for pages with an odd number.
    pub(crate) odd: Option<usize>,
    /// The one for the last page of the section, in place of the other two.
    pub(crate) last: Option<usize>,
    /// The ones for the pages of the section with these numbers, counted from 1, in place of
    /// all the others, sorted by number with one for each.
    pub(crate) numbered: Vec<(u32, usize)>,
}

impl Block {
    /// The heap bytes this block owns directly, not counting what it holds.
    pub(crate) fn heap(&self) -> usize {
        match self {
            Self::Paragraph(paragraph) => match &paragraph.role {
                Role::Heading {
                    label: Some(label), ..
                } => label.capacity(),
                Role::ListItem {
                    marker: Marker::Label(label),
                    ..
                } => label.capacity(),
                Role::Body | Role::Heading { .. } | Role::ListItem { .. } => 0,
            },
            Self::Table(_)
            | Self::PageBreak
            | Self::PageWithin
            | Self::Running { .. }
            | Self::Hide { .. }
            | Self::MasterPages(_) => 0,
        }
    }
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
    /// A reference to the comment at this index of [`Document::comments`].
    CommentRef(usize),
    /// An equation as LaTeX.
    Math {
        /// The LaTeX, without delimiters.
        latex: String,
        /// Whether it stands on its own lines, which it may only when it is all its paragraph holds.
        display: bool,
    },
    /// The number of the page that shows it, in a header or footer.
    PageNumber,
    /// A picture, by its alternative text.
    Image {
        /// The alternative text, or empty.
        alt: String,
        /// Where its picture is, such as `BinData/BIN0001.png`, or `None` when the file has none.
        target: Option<String>,
    },
}

impl Inline {
    /// The heap bytes this piece owns.
    pub(crate) fn heap(&self) -> usize {
        match self {
            Self::Text { text, .. } => text.capacity(),
            Self::Link { target, .. } => target.capacity(),
            Self::Anchor(name) => name.capacity(),
            Self::Math { latex, .. } => latex.capacity(),
            Self::Ruby { base, reading } => base.capacity().saturating_add(reading.capacity()),
            Self::Image { alt, target } => alt
                .capacity()
                .saturating_add(target.as_ref().map_or(0, String::capacity)),
            Self::LineBreak | Self::NoteRef(_) | Self::CommentRef(_) | Self::PageNumber => 0,
        }
    }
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

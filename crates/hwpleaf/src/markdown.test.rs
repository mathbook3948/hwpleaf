use super::*;
use crate::model::Cell;
use crate::model::Inline;
use crate::model::Pages;
use crate::model::Row;
use crate::model::RunningKind;
use crate::model::Table;
use crate::model::TextStyle;
use crate::model::Vertical;

fn text(text: &str) -> Inline {
    Inline::Text {
        text: text.to_string(),
        style: TextStyle::default(),
    }
}

fn styled(text: &str, style: TextStyle) -> Inline {
    Inline::Text {
        text: text.to_string(),
        style,
    }
}

fn body(inlines: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        role: Role::Body,
        inlines,
    })
}

fn render_blocks(blocks: Vec<Block>) -> String {
    render(
        &Document {
            blocks,
            notes: Vec::new(),
            comments: Vec::new(),
            running: Vec::new(),
        },
        &mut Budget::unlimited(),
    )
    .unwrap()
}

fn cell(blocks: Vec<Block>, columns: u32, rows: u32) -> Cell {
    Cell {
        blocks,
        columns,
        rows,
    }
}

fn simple(content: &str) -> Cell {
    cell(vec![body(vec![text(content)])], 1, 1)
}

#[test]
fn an_empty_document_is_empty() {
    assert_eq!(render_blocks(Vec::new()), "");
}

#[test]
fn special_characters_in_text_are_escaped() {
    let block = body(vec![text("a_b *c* `d` <e> [f] ~g~ $h \\ & &amp; ![i]")]);
    assert_eq!(
        render_blocks(vec![block]),
        "a\\_b \\*c\\* \\`d\\` \\<e\\> \\[f\\] \\~g\\~ \\$h \\\\ & \\&amp; \\!\\[i\\]\n"
    );
}

#[test]
fn a_paragraph_that_looks_like_block_syntax_is_escaped_at_its_start() {
    for (source, expected) in [
        ("# not a heading", "\\# not a heading"),
        ("- not a bullet", "\\- not a bullet"),
        ("1. not a list", "1\\. not a list"),
        ("+ plus", "\\+ plus"),
    ] {
        assert_eq!(
            render_blocks(vec![body(vec![text(source)])]),
            format!("{expected}\n")
        );
    }
}

#[test]
fn a_heading_ending_in_hashes_keeps_them() {
    let block = Block::Paragraph(Paragraph {
        role: Role::Heading {
            level: 2,
            label: None,
        },
        inlines: vec![text("C #")],
    });
    assert_eq!(render_blocks(vec![block]), "## C \\#\n");
}

#[test]
fn a_heading_flattens_line_breaks_and_writes_its_label() {
    let block = Block::Paragraph(Paragraph {
        role: Role::Heading {
            level: 1,
            label: Some("1.".to_string()),
        },
        inlines: vec![text("one"), Inline::LineBreak, text("two")],
    });
    assert_eq!(render_blocks(vec![block]), "# 1. one two\n");
}

#[test]
fn emphasis_moves_spaces_outside_its_delimiters() {
    let bold = TextStyle {
        bold: true,
        ..TextStyle::default()
    };
    let block = body(vec![styled(" bold ", bold), text("tail")]);
    assert_eq!(render_blocks(vec![block]), "**bold** tail\n");
}

#[test]
fn a_plain_space_between_two_bold_runs_joins_them() {
    let bold = TextStyle {
        bold: true,
        ..TextStyle::default()
    };
    let underline = TextStyle {
        underline: true,
        ..TextStyle::default()
    };
    let block = body(vec![
        styled("(a)", bold),
        text(" "),
        styled("b", bold),
        text(" c "),
        styled("d", bold),
    ]);
    assert_eq!(render_blocks(vec![block]), "**(a) b** c **d**\n");
    let lined = body(vec![
        styled("a", underline),
        text(" "),
        styled("b", underline),
    ]);
    assert_eq!(render_blocks(vec![lined]), "<u>a</u> <u>b</u>\n");
}

#[test]
fn bold_lines_of_a_cell_are_one_bold_span() {
    let bold = TextStyle {
        bold: true,
        ..TextStyle::default()
    };
    let lines = cell(
        vec![
            body(vec![styled("one", bold), Inline::LineBreak]),
            body(vec![styled("two", bold)]),
            body(vec![
                styled("three", bold),
                Inline::LineBreak,
                styled("four", bold),
            ]),
        ],
        1,
        1,
    );
    let table = Block::Table(Table {
        rows: vec![
            Row { cells: vec![lines] },
            Row {
                cells: vec![simple("x")],
            },
        ],
    });
    assert_eq!(
        render_blocks(vec![table]),
        "| **one<br>two<br>three<br>four** |\n| --- |\n| x |\n"
    );
}

#[test]
fn an_empty_paragraph_between_lines_of_a_cell_leaves_one_break() {
    let lines = cell(
        vec![
            body(vec![text("a"), Inline::LineBreak]),
            body(Vec::new()),
            body(vec![text("b")]),
        ],
        1,
        1,
    );
    let table = Block::Table(Table {
        rows: vec![
            Row { cells: vec![lines] },
            Row {
                cells: vec![simple("x")],
            },
        ],
    });
    assert_eq!(render_blocks(vec![table]), "| a<br>b |\n| --- |\n| x |\n");
}

#[test]
fn bold_and_italic_over_the_same_text_use_three_stars() {
    let both = TextStyle {
        bold: true,
        italic: true,
        ..TextStyle::default()
    };
    assert_eq!(
        render_blocks(vec![body(vec![styled("x", both)])]),
        "***x***\n"
    );
}

#[test]
fn raised_and_lowered_text_and_underline_use_html() {
    let up = TextStyle {
        vertical: Vertical::Superscript,
        underline: true,
        ..TextStyle::default()
    };
    assert_eq!(
        render_blocks(vec![body(vec![styled("x", up)])]),
        "<u><sup>x</sup></u>\n"
    );
}

#[test]
fn code_text_is_a_code_span_that_survives_backticks() {
    let code = TextStyle {
        code: true,
        ..TextStyle::default()
    };
    assert_eq!(
        render_blocks(vec![body(vec![styled("a`b", code)])]),
        "``a`b``\n"
    );
}

#[test]
fn a_hard_break_is_a_backslash_and_a_newline() {
    let block = body(vec![text("a"), Inline::LineBreak, text("b")]);
    assert_eq!(render_blocks(vec![block]), "a\\\nb\n");
}

#[test]
fn a_link_label_keeps_its_emphasis_and_its_target_is_wrapped_when_needed() {
    let bold = TextStyle {
        bold: true,
        ..TextStyle::default()
    };
    let link = |target: &str| Inline::Link {
        target: target.to_string(),
        inlines: vec![styled("go", bold)],
    };
    assert_eq!(
        render_blocks(vec![body(vec![link("http://a.b/c")])]),
        "[**go**](http://a.b/c)\n"
    );
    assert_eq!(
        render_blocks(vec![body(vec![link("a b(c)")])]),
        "[**go**](<a b(c)>)\n"
    );
}

#[test]
fn a_link_with_no_label_shows_its_target_and_one_with_neither_is_dropped() {
    let empty = Inline::Link {
        target: "http://x.y".to_string(),
        inlines: Vec::new(),
    };
    let nothing = Inline::Link {
        target: String::new(),
        inlines: Vec::new(),
    };
    assert_eq!(
        render_blocks(vec![body(vec![text("a "), empty, nothing])]),
        "a [http://x.y](http://x.y)\n"
    );
}

#[test]
fn an_image_is_alt_text_and_a_path() {
    let image = Inline::Image {
        alt: "a [b]".to_string(),
        target: Some("BinData/BIN0001.png".to_string()),
    };
    assert_eq!(
        render_blocks(vec![body(vec![image])]),
        "![a \\[b\\]](BinData/BIN0001.png)\n"
    );
}

#[test]
fn an_anchor_is_an_html_anchor_with_an_escaped_name() {
    let block = body(vec![Inline::Anchor("a\"b<".to_string()), text("x")]);
    assert_eq!(render_blocks(vec![block]), "<a id=\"a&quot;b&lt;\"></a>x\n");
}

#[test]
fn math_is_dollar_delimited_and_adjacent_math_is_separated() {
    let block = body(vec![math("a", false), math("b", false)]);
    assert_eq!(render_blocks(vec![block]), "$a$ $b$\n");
}

fn math(latex: &str, display: bool) -> Inline {
    Inline::Math {
        latex: latex.to_string(),
        display,
    }
}

#[test]
fn display_math_stands_on_its_own_lines_except_in_a_heading_or_a_cell() {
    assert_eq!(
        render_blocks(vec![body(vec![math("a", true)])]),
        "$$\na\n$$\n"
    );
    let heading = Block::Paragraph(Paragraph {
        role: Role::Heading {
            level: 2,
            label: None,
        },
        inlines: vec![math("a", true)],
    });
    assert_eq!(render_blocks(vec![heading]), "## $a$\n");
    let table = Block::Table(Table {
        rows: vec![Row {
            cells: vec![cell(vec![body(vec![math("a|b", true)])], 1, 1)],
        }],
    });
    assert_eq!(render_blocks(vec![table]), "| $a\\|b$ |\n| --- |\n");
}

#[test]
fn rows_of_one_cell_across_the_top_of_a_table_are_its_title_lines() {
    let row = |cells: Vec<Cell>| Row { cells };
    let table = Block::Table(Table {
        rows: vec![
            row(vec![cell(vec![body(vec![text("Title")])], 3, 1)]),
            row(vec![cell(vec![body(vec![text("(unit)")])], 3, 1)]),
            row(vec![simple("a"), simple("b"), simple("c")]),
            row(vec![cell(vec![body(vec![text("note")])], 3, 1)]),
            row(vec![simple("1"), simple("2"), simple("3")]),
        ],
    });
    assert_eq!(
        render_blocks(vec![table]),
        "Title\n\n(unit)\n\n| a | b | c |\n| --- | --- | --- |\n| note |\n| 1 | 2 | 3 |\n"
    );
    let side = Block::Table(Table {
        rows: vec![
            row(vec![
                cell(vec![body(vec![text("side")])], 1, 2),
                simple("x"),
            ]),
            row(vec![simple("y")]),
        ],
    });
    assert_eq!(
        render_blocks(vec![side]),
        "| side | x |\n| --- | --- |\n| side | y |\n"
    );
    let single = Block::Table(Table {
        rows: vec![row(vec![simple("only")])],
    });
    assert_eq!(render_blocks(vec![single]), "| only |\n| --- |\n");
}

#[test]
fn display_math_in_a_list_item_is_indented_with_its_text() {
    let item = Block::Paragraph(Paragraph {
        role: Role::ListItem {
            depth: 0,
            marker: Marker::Bullet,
        },
        inlines: vec![math("a", true)],
    });
    assert_eq!(render_blocks(vec![item]), "- $$\n  a\n  $$\n");
}

#[test]
fn list_items_nest_by_depth() {
    let item = |depth: u8, marker: Marker, label: &str| {
        Block::Paragraph(Paragraph {
            role: Role::ListItem { depth, marker },
            inlines: vec![text(label)],
        })
    };
    let blocks = vec![
        item(0, Marker::Number(1), "one"),
        item(1, Marker::Bullet, "sub"),
        item(1, Marker::Label("(a)".to_string()), "labelled"),
        item(0, Marker::Number(2), "two"),
    ];
    assert_eq!(
        render_blocks(blocks),
        "1. one\n   - sub\n   - (a) labelled\n2. two\n"
    );
}

#[test]
fn a_table_is_gfm_with_pipes_escaped_in_its_cells() {
    let table = Table {
        rows: vec![
            Row {
                cells: vec![simple("a|b"), simple("c")],
            },
            Row {
                cells: vec![simple("d"), simple("e")],
            },
        ],
    };
    assert_eq!(
        render_blocks(vec![Block::Table(table)]),
        "| a\\|b | c |\n| --- | --- |\n| d | e |\n"
    );
}

#[test]
fn paragraphs_of_a_cell_are_joined_with_line_breaks() {
    let two = cell(vec![body(vec![text("a")]), body(vec![text("b")])], 1, 1);
    let table = Table {
        rows: vec![Row { cells: vec![two] }],
    };
    assert_eq!(
        render_blocks(vec![Block::Table(table)]),
        "| a<br>b |\n| --- |\n"
    );
}

#[test]
fn a_merged_label_cell_is_repeated_down_its_rows_and_a_long_one_is_not() {
    let long = "x".repeat(70);
    let table = Table {
        rows: vec![
            Row {
                cells: vec![
                    cell(vec![body(vec![text("tag")])], 1, 2),
                    simple("a"),
                    cell(vec![body(vec![text(&long)])], 1, 2),
                ],
            },
            Row {
                cells: vec![simple("b")],
            },
        ],
    };
    assert_eq!(
        render_blocks(vec![Block::Table(table)]),
        format!("| tag | a | {long} |\n| --- | --- | --- |\n| tag | b |\n")
    );
}

#[test]
fn a_merged_cell_that_shows_a_picture_is_not_repeated_down_its_rows() {
    let picture = |alt: &str| Inline::Image {
        alt: alt.to_string(),
        target: Some("BinData/BIN0001.bmp".to_string()),
    };
    let linked = Inline::Link {
        target: "https://example.com".to_string(),
        inlines: vec![picture("")],
    };
    let table = Table {
        rows: vec![
            Row {
                cells: vec![
                    cell(vec![body(vec![picture("")])], 1, 2),
                    simple("a"),
                    cell(vec![body(vec![text("logo "), linked])], 1, 2),
                ],
            },
            Row {
                cells: vec![simple("b")],
            },
        ],
    };
    let rendered = render_blocks(vec![Block::Table(table)]);
    assert_eq!(rendered.matches("BIN0001").count(), 2, "{rendered}");
    assert!(rendered.ends_with("|  | b |\n"), "{rendered}");
}

#[test]
fn a_cell_that_holds_a_list_shows_it_as_html() {
    let item = |marker: Marker, label: &str| {
        Block::Paragraph(Paragraph {
            role: Role::ListItem { depth: 0, marker },
            inlines: vec![text(label)],
        })
    };
    let holder = cell(
        vec![item(Marker::Bullet, "x"), item(Marker::Bullet, "y")],
        1,
        1,
    );
    let table = Table {
        rows: vec![Row {
            cells: vec![holder],
        }],
    };
    assert_eq!(
        render_blocks(vec![Block::Table(table)]),
        "| <ul><li>x</li><li>y</li></ul> |\n| --- |\n"
    );
}

#[test]
fn a_nested_table_is_html_with_spans_and_a_textless_one_vanishes() {
    let inner = Table {
        rows: vec![
            Row {
                cells: vec![cell(vec![body(vec![text("h")])], 2, 1)],
            },
            Row {
                cells: vec![simple("a"), simple("b")],
            },
        ],
    };
    let empty = Table {
        rows: vec![Row {
            cells: vec![cell(Vec::new(), 1, 1)],
        }],
    };
    let outer = Table {
        rows: vec![Row {
            cells: vec![cell(vec![Block::Table(inner), Block::Table(empty)], 1, 1)],
        }],
    };
    assert_eq!(
        render_blocks(vec![Block::Table(outer)]),
        "| <table><tr><th colspan=\"2\">h</th></tr><tr><td>a</td><td>b</td></tr></table> |\n| --- |\n"
    );
}

#[test]
fn columns_and_rows_that_hold_no_text_are_left_out() {
    let table = Table {
        rows: vec![
            Row {
                cells: vec![simple(""), simple(""), simple("")],
            },
            Row {
                cells: vec![simple("a"), simple(""), simple("b")],
            },
            Row {
                cells: vec![simple(""), simple(""), simple("")],
            },
            Row {
                cells: vec![simple("c"), simple(""), simple("")],
            },
        ],
    };
    let blank = Table {
        rows: vec![Row {
            cells: vec![simple(""), simple("")],
        }],
    };
    assert_eq!(
        render_blocks(vec![Block::Table(table), Block::Table(blank)]),
        "| a | b |\n| --- | --- |\n| c |\n"
    );
}

#[test]
fn a_row_that_only_repeats_a_merged_label_is_left_out() {
    let table = Table {
        rows: vec![
            Row {
                cells: vec![simple("head"), simple("value")],
            },
            Row {
                cells: vec![cell(vec![body(vec![text("kind")])], 1, 3), simple("x")],
            },
            Row {
                cells: vec![simple("")],
            },
            Row {
                cells: vec![simple("")],
            },
        ],
    };
    assert_eq!(
        render_blocks(vec![Block::Table(table)]),
        "| head | value |\n| --- | --- |\n| kind | x |\n"
    );
}

#[test]
fn a_table_with_no_cells_renders_nothing() {
    let table = Table {
        rows: vec![Row::default()],
    };
    assert_eq!(render_blocks(vec![Block::Table(table)]), "");
}

#[test]
fn page_breaks_mark_pages_only_when_content_fills_them() {
    let blocks = vec![
        Block::PageBreak,
        body(vec![text("a")]),
        Block::PageBreak,
        Block::PageBreak,
        body(vec![text("b")]),
        Block::PageBreak,
    ];
    assert_eq!(
        render_blocks(blocks),
        "<!-- page 1 -->\n\na\n\n<!-- page 2 -->\n\nb\n"
    );
}

#[test]
fn notes_are_defined_after_the_body_and_indent_their_further_paragraphs() {
    let document = Document {
        blocks: vec![body(vec![text("x"), Inline::NoteRef(0)])],
        notes: vec![crate::model::Note {
            blocks: vec![body(vec![text("first")]), body(vec![text("second")])],
        }],
        comments: Vec::new(),
        running: Vec::new(),
    };
    assert_eq!(
        render(&document, &mut Budget::unlimited()).unwrap(),
        "x[^1]\n\n[^1]: first\n\n    second\n"
    );
}

fn running_text(inlines: Vec<Inline>, numbered: bool) -> crate::model::Running {
    crate::model::Running {
        blocks: vec![body(inlines)],
        numbered,
    }
}

fn paged_with_footer(running: crate::model::Running, pages: usize) -> String {
    let mut blocks = vec![Block::Running {
        kind: RunningKind::Footer,
        pages: Pages::Both,
        index: 0,
    }];
    for _ in 0..pages {
        blocks.push(Block::PageBreak);
        blocks.push(body(vec![text("p")]));
    }
    render(
        &Document {
            blocks,
            notes: Vec::new(),
            comments: Vec::new(),
            running: vec![running],
        },
        &mut Budget::unlimited(),
    )
    .unwrap()
}

#[test]
fn a_page_number_in_a_footer_is_the_number_of_each_page() {
    let footer = running_text(vec![text("Page "), Inline::PageNumber, text(" of 3")], true);
    let out = paged_with_footer(footer, 3);
    for page in 1..=3 {
        assert!(out.contains(&format!(
            "<!-- footer -->\nPage {page} of 3\n<!-- /footer -->"
        )));
    }
}

#[test]
fn a_page_number_is_written_as_the_digits_it_replaces() {
    let cases: Vec<Vec<Inline>> = vec![
        vec![Inline::PageNumber, text(".")],
        vec![Inline::PageNumber, text(") x")],
        vec![text("&#"), Inline::PageNumber, text(";")],
        vec![
            styled(
                "a",
                TextStyle {
                    bold: true,
                    ..TextStyle::default()
                },
            ),
            Inline::PageNumber,
        ],
        vec![
            Inline::PageNumber,
            styled(
                "b",
                TextStyle {
                    italic: true,
                    ..TextStyle::default()
                },
            ),
        ],
        vec![text("www.example.org/"), Inline::PageNumber],
        vec![Inline::Link {
            target: "http://x.org".to_string(),
            inlines: vec![Inline::PageNumber],
        }],
    ];
    for inlines in cases {
        let digits: Vec<Inline> = inlines
            .iter()
            .map(|inline| match inline {
                Inline::PageNumber => text("12"),
                Inline::Link { target, .. } => Inline::Link {
                    target: target.clone(),
                    inlines: vec![text("12")],
                },
                other => other.clone(),
            })
            .collect();
        let numbered = render_page_twelve(running_text(inlines.clone(), true));
        let plain = render_page_twelve(running_text(digits, false));
        assert_eq!(numbered, plain, "{inlines:?}");
    }
}

fn render_page_twelve(running: crate::model::Running) -> String {
    let out = paged_with_footer(running, 12);
    out.split("<!-- page 12 -->")
        .nth(1)
        .unwrap_or_default()
        .to_string()
}

#[test]
fn a_footer_shown_after_its_first_page_is_spliced_not_rendered_again() {
    let footer = running_text(vec![Inline::PageNumber], true);
    let (_, one) = crate::work::measure(|| paged_with_footer(footer.clone(), 10));
    let (_, many) = crate::work::measure(|| paged_with_footer(footer, 40));
    assert!(many <= 5 * one + 64, "{one} then {many}");
}

fn heading(inlines: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        role: Role::Heading {
            level: 2,
            label: None,
        },
        inlines,
    })
}

fn bold() -> TextStyle {
    TextStyle {
        bold: true,
        ..TextStyle::default()
    }
}

#[test]
fn a_heading_is_written_without_the_emphasis_that_covers_it() {
    assert_eq!(
        render_blocks(vec![heading(vec![styled("Title", bold())])]),
        "## Title\n"
    );
    assert_eq!(
        render_blocks(vec![heading(vec![text("Part "), styled("bold", bold())])]),
        "## Part **bold**\n"
    );
}

#[test]
fn a_heading_in_a_cell_keeps_its_emphasis() {
    let blocks = vec![Block::Table(Table {
        rows: vec![Row {
            cells: vec![cell(vec![heading(vec![styled("Title", bold())])], 1, 1)],
        }],
    })];
    assert_eq!(render_blocks(blocks), "| **Title** |\n| --- |\n");
}

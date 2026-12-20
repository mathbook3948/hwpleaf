use crate::fixture::BOLD;
use crate::fixture::ITALIC;
use crate::fixture::Para;
use crate::fixture::STRIKE;
use crate::fixture::SUBSCRIPT;
use crate::fixture::SUPERSCRIPT;
use crate::fixture::Shapes;
use crate::fixture::UNDERLINE;
use crate::fixture::bin_data;
use crate::fixture::bookmark;
use crate::fixture::bullet;
use crate::fixture::caption;
use crate::fixture::cell;
use crate::fixture::char_shape;
use crate::fixture::equation;
use crate::fixture::field;
use crate::fixture::floating_text_box;
use crate::fixture::form;
use crate::fixture::group;
use crate::fixture::in_line_table;
use crate::fixture::markdown;
use crate::fixture::note;
use crate::fixture::numbering;
use crate::fixture::overlap;
use crate::fixture::para_shape;
use crate::fixture::para_shape_with;
use crate::fixture::picture;
use crate::fixture::picture_component;
use crate::fixture::rectangle_component;
use crate::fixture::ruby;
use crate::fixture::section_definition;
use crate::fixture::section_with_page;
use crate::fixture::section_with_paper;
use crate::fixture::split_table;
use crate::fixture::style;
use crate::fixture::table;
use crate::fixture::text_box;

fn plain(paras: &[Para]) -> String {
    markdown(&Shapes::plain(), paras)
}

fn styled(shapes: &[u32], paras: &[Para]) -> String {
    let mut base = Shapes::plain();
    base.char_shapes = shapes
        .iter()
        .map(|attributes| char_shape(*attributes))
        .collect();
    markdown(&base, paras)
}

#[test]
fn paragraphs_are_separated_by_a_blank_line() {
    assert_eq!(
        plain(&[Para::new().text("one"), Para::new().text("two")]),
        "one\n\ntwo\n"
    );
}

#[test]
fn empty_paragraphs_leave_no_trace() {
    assert_eq!(
        plain(&[Para::new(), Para::new().text("one"), Para::new().text("  ")]),
        "one\n"
    );
}

#[test]
fn a_line_break_is_a_hard_break_and_a_tab_stays_a_tab() {
    let para = Para::new()
        .text("a")
        .unit(10)
        .text("b")
        .inline_control(9)
        .text("c");
    assert_eq!(plain(&[para]), "a\\\nb\tc\n");
}

#[test]
fn emphasis_follows_the_character_shape_of_each_run() {
    let para = Para::new()
        .run(0)
        .text("plain ")
        .run(1)
        .text("bold")
        .run(0)
        .text(" ")
        .run(2)
        .text("italic")
        .run(0)
        .text(" ")
        .run(3)
        .text("struck");
    assert_eq!(
        styled(&[0, BOLD, ITALIC, STRIKE], &[para]),
        "plain **bold** *italic* ~~struck~~\n"
    );
}

#[test]
fn underline_and_baseline_shifts_become_html() {
    let para = Para::new()
        .run(0)
        .text("a")
        .run(1)
        .text("u")
        .run(0)
        .text("b")
        .run(2)
        .text("2")
        .run(0)
        .text("c")
        .run(3)
        .text("i");
    assert_eq!(
        styled(&[0, UNDERLINE, SUPERSCRIPT, SUBSCRIPT], &[para]),
        "a<u>u</u>b<sup>2</sup>c<sub>i</sub>\n"
    );
}

#[test]
fn bold_italic_runs_merge_into_one_span() {
    let para = Para::new().run(0).text("x ").run(1).text("both");
    assert_eq!(styled(&[0, BOLD | ITALIC], &[para]), "x ***both***\n");
}

fn outline_shapes() -> Shapes {
    let mut shapes = Shapes::plain();
    shapes.para_shapes = vec![
        para_shape(0, 0, 0),
        para_shape(1, 0, 0),
        para_shape(1, 1, 0),
        para_shape(1, 9 & 7, 0),
    ];
    shapes.numberings = vec![numbering(&[("^1.", 0), ("^2.", 8), ("(^3)", 1)])];
    shapes
        .styles
        .push(style("\u{AC1C}\u{C694} 2", "Outline 2", 0, 0));
    shapes.styles.push(style("x", "Outline 3", 0, 0));
    shapes
}

fn with_outline(paras: Vec<Para>) -> Vec<Para> {
    let mut all = vec![Para::new().control(2, b"secd", section_definition(1, 1, 0))];
    all.extend(paras);
    all
}

#[test]
fn an_outline_paragraph_is_a_heading_with_its_outline_label() {
    let paras = with_outline(vec![
        Para::new().shape(1).text("First"),
        Para::new().shape(2).text("Sub"),
        Para::new().shape(2).text("Next"),
        Para::new().shape(1).text("Second"),
        Para::new().shape(0).text("body"),
    ]);
    assert_eq!(
        markdown(&outline_shapes(), &paras),
        "# 1. First\n\n## \u{AC00}. Sub\n\n## \u{B098}. Next\n\n# 2. Second\n\nbody\n"
    );
}

#[test]
fn a_deeper_outline_level_is_capped_at_heading_six() {
    let mut shapes = outline_shapes();
    shapes.para_shapes.push(para_shape(1, 6, 0));
    let paras = with_outline(vec![Para::new().shape(4).text("deep")]);
    assert!(markdown(&shapes, &paras).starts_with("###### "));
}

#[test]
fn a_style_named_outline_makes_a_heading_without_a_label() {
    let paras = vec![
        Para::new().style(1).text("Title two"),
        Para::new().style(2).text("Title three"),
    ];
    assert_eq!(
        markdown(&outline_shapes(), &paras),
        "## Title two\n\n### Title three\n"
    );
}

#[test]
fn a_style_named_outline_on_more_than_two_lines_is_body_text() {
    let paras = vec![
        Para::new()
            .style(1)
            .lines(&[(0, 0), (1000, 0)])
            .text("Title two"),
        Para::new()
            .style(1)
            .lines(&[(2000, 0), (3000, 0), (4000, 0)])
            .text("A long paragraph of body text"),
    ];
    assert_eq!(
        markdown(&outline_shapes(), &paras),
        "## Title two\n\nA long paragraph of body text\n"
    );
}

#[test]
fn the_outline_label_is_empty_when_the_numbering_shows_none() {
    let mut shapes = outline_shapes();
    shapes.numberings = vec![numbering(&[("", 0)])];
    let paras = with_outline(vec![Para::new().shape(1).text("Plain")]);
    assert_eq!(markdown(&shapes, &paras), "# Plain\n");
}

fn list_shapes() -> Shapes {
    let mut shapes = Shapes::plain();
    shapes.numberings = vec![
        numbering(&[("^1.", 0), ("^2)", 8), ("(^3)", 3)]),
        numbering(&[("^1", 13)]),
    ];
    shapes.bullets = vec![bullet(0xF06C)];
    shapes.para_shapes = vec![
        para_shape(0, 0, 0),
        para_shape(2, 0, 1),
        para_shape(2, 1, 1),
        para_shape(2, 2, 1),
        para_shape(3, 0, 1),
        para_shape(2, 0, 2),
    ];
    shapes
}

#[test]
fn numbered_paragraphs_count_per_level_and_reset_deeper_levels() {
    let paras = vec![
        Para::new().shape(1).text("one"),
        Para::new().shape(2).text("a"),
        Para::new().shape(2).text("b"),
        Para::new().shape(1).text("two"),
        Para::new().shape(2).text("again"),
    ];
    assert_eq!(
        markdown(&list_shapes(), &paras),
        "1. one\n   - \u{AC00}) a\n   - \u{B098}) b\n2. two\n   - \u{AC00}) again\n"
    );
}

#[test]
fn a_third_level_label_uses_the_format_of_its_level() {
    let paras = vec![
        Para::new().shape(1).text("one"),
        Para::new().shape(2).text("a"),
        Para::new().shape(3).text("deep"),
        Para::new().shape(3).text("deeper"),
    ];
    let text = markdown(&list_shapes(), &paras);
    assert_eq!(
        text,
        "1. one\n   - \u{AC00}) a\n     - (i) deep\n     - (ii) deeper\n"
    );
}

#[test]
fn a_bullet_paragraph_is_a_bullet_item() {
    let paras = vec![
        Para::new().shape(4).text("x"),
        Para::new().shape(4).text("y"),
    ];
    assert_eq!(markdown(&list_shapes(), &paras), "- x\n- y\n");
}

#[test]
fn a_numbering_is_counted_apart_from_the_others() {
    let paras = vec![
        Para::new().shape(1).text("a"),
        Para::new().shape(5).text("b"),
        Para::new().shape(1).text("c"),
        Para::new().shape(5).text("d"),
    ];
    assert_eq!(
        markdown(&list_shapes(), &paras),
        "1. a\n- \u{4E00} b\n2. c\n- \u{4E8C} d\n"
    );
}

#[test]
fn a_paragraph_that_names_a_missing_numbering_is_body_text() {
    let mut shapes = list_shapes();
    shapes.para_shapes.push(para_shape(2, 0, 9));
    assert_eq!(
        markdown(&shapes, &[Para::new().shape(6).text("lost")]),
        "lost\n"
    );
}

#[test]
fn a_table_has_its_first_row_as_the_header() {
    let cells = vec![
        cell(0, 0, "a"),
        cell(0, 1, "b"),
        cell(1, 0, "c"),
        cell(1, 1, "d"),
    ];
    let para = Para::new().control(11, b"tbl ", table(1, 2, 2, &cells, &[]));
    assert_eq!(plain(&[para]), "| a | b |\n| --- | --- |\n| c | d |\n");
}

#[test]
fn a_cell_that_spans_rows_and_columns_is_shown_once() {
    let cells = vec![
        cell(0, 0, "wide").span(1, 2),
        cell(1, 0, "tall").span(2, 1),
        cell(1, 1, "x"),
        cell(1, 2, "y"),
        cell(2, 1, "z"),
        cell(2, 2, "w"),
    ];
    let para = Para::new().control(11, b"tbl ", table(1, 3, 3, &cells, &[]));
    assert_eq!(
        plain(&[para]),
        "| wide |  |  |\n| --- | --- | --- |\n| tall | x | y |\n| tall | z | w |\n"
    );
}

#[test]
fn cells_in_file_order_other_than_reading_order_are_sorted_by_address() {
    let cells = vec![
        cell(1, 0, "c"),
        cell(0, 1, "b"),
        cell(0, 0, "a"),
        cell(1, 1, "d"),
    ];
    let para = Para::new().control(11, b"tbl ", table(1, 2, 2, &cells, &[]));
    assert_eq!(plain(&[para]), "| a | b |\n| --- | --- |\n| c | d |\n");
}

#[test]
fn a_table_in_a_cell_is_html() {
    let inner = Para::new().control(
        11,
        b"tbl ",
        table(
            1,
            2,
            2,
            &[
                cell(0, 0, "p"),
                cell(0, 1, "q"),
                cell(1, 0, "r"),
                cell(1, 1, "s"),
            ],
            &[],
        ),
    );
    let outer = vec![
        cell(0, 0, "head"),
        cell(0, 1, "side"),
        cell(1, 0, "").paras(vec![Para::new().text("t"), inner]),
        cell(1, 1, "u"),
    ];
    let para = Para::new().control(11, b"tbl ", table(1, 2, 2, &outer, &[]));
    let text = plain(&[para]);
    assert!(
        text.contains(
            "t<br><table><tr><th>p</th><th>q</th></tr><tr><td>r</td><td>s</td></tr></table>"
        ),
        "{text}"
    );
}

#[test]
fn a_caption_goes_before_or_after_the_table_by_its_side() {
    let cells = vec![
        cell(0, 0, "a"),
        cell(0, 1, "b"),
        cell(1, 0, "c"),
        cell(1, 1, "d"),
    ];
    let below = caption(2, 3, &[Para::new().text("below")]);
    let above = caption(2, 2, &[Para::new().text("above")]);
    let text = plain(&[
        Para::new().control(11, b"tbl ", table(1, 2, 2, &cells, &below)),
        Para::new().control(11, b"tbl ", table(1, 2, 2, &cells, &above)),
    ]);
    assert_eq!(
        text,
        "| a | b |\n| --- | --- |\n| c | d |\n\nbelow\n\nabove\n\n| a | b |\n| --- | --- |\n| c | d |\n"
    );
}

#[test]
fn a_box_set_in_a_line_of_text_is_written_in_that_line() {
    let boxed = |text: &str| in_line_table(1, &[cell(0, 0, text)]);
    let para = Para::new()
        .text("see ")
        .control(11, b"tbl ", boxed("one"))
        .control(11, b"tbl ", boxed("two"))
        .text("and")
        .control(11, b"tbl ", boxed("three"))
        .text(" end");
    assert_eq!(plain(&[para]), "see one two and three end\n");
}

#[test]
fn a_box_takes_a_space_only_between_latin_letters_or_digits() {
    let boxed = |text: &str| in_line_table(1, &[cell(0, 0, text)]);
    let para = Para::new()
        .text("\u{C81C}")
        .control(11, b"tbl ", boxed("3"))
        .text("\u{C870}(")
        .control(11, b"tbl ", boxed("12"))
        .control(11, b"tbl ", boxed("18"))
        .text(")");
    assert_eq!(plain(&[para]), "\u{C81C}3\u{C870}(12 18)\n");
}

#[test]
fn a_box_in_a_link_stays_a_block() {
    let para = Para::new()
        .text("see ")
        .control(
            3,
            b"%hlk",
            field(1, b"%hlk", "http\\://example.com/;1;0;0;"),
        )
        .text("a ")
        .control(11, b"tbl ", in_line_table(1, &[cell(0, 0, "box")]))
        .text(" b")
        .field_end()
        .text(" end");
    assert_eq!(
        plain(&[para]),
        "see [a  b](http://example.com/) end\n\nbox\n"
    );
}

#[test]
fn a_box_at_the_edge_of_its_line_or_out_of_line_stays_a_block() {
    let one = vec![cell(0, 0, "box")];
    let text = plain(&[
        Para::new()
            .control(11, b"tbl ", in_line_table(1, &one))
            .text(" after"),
        Para::new()
            .text("before ")
            .control(11, b"tbl ", table(1, 1, 1, &one, &[]))
            .text(" after"),
    ]);
    assert_eq!(text, "after\n\nbox\n\nbefore  after\n\nbox\n");
}

#[test]
fn a_table_of_empty_cells_around_one_cell_is_written_as_that_cell() {
    let padded = vec![cell(0, 0, ""), cell(1, 0, "title"), cell(2, 0, " ")];
    let form = vec![cell(0, 0, "name"), cell(1, 0, "")];
    let text = plain(&[
        Para::new().control(11, b"tbl ", table(1, 3, 1, &padded, &[])),
        Para::new().control(11, b"tbl ", table(1, 2, 1, &form, &[])),
    ]);
    assert_eq!(text, "title\n\nname\n");
}

#[test]
fn a_frame_of_one_filled_cell_per_row_stacks_its_cells_as_blocks() {
    let nested = || {
        Para::new().control(
            11,
            b"tbl ",
            table(
                1,
                2,
                2,
                &[
                    cell(0, 0, "p"),
                    cell(0, 1, "q"),
                    cell(1, 0, "r"),
                    cell(1, 1, "s"),
                ],
                &[],
            ),
        )
    };
    let column = vec![
        cell(2, 0, "tail"),
        cell(0, 0, "title"),
        cell(1, 0, "").paras(vec![Para::new().text("lead"), nested()]),
    ];
    let titled = vec![
        cell(0, 0, " "),
        cell(0, 1, "box"),
        cell(1, 0, "").span(1, 2).paras(vec![nested()]),
    ];
    let list = vec![cell(0, 0, "one"), cell(1, 0, "two")];
    let side = vec![
        cell(0, 0, "label").span(2, 1),
        cell(1, 1, "").paras(vec![nested()]),
    ];
    let text = plain(&[
        Para::new().control(11, b"tbl ", table(1, 3, 1, &column, &[])),
        Para::new().control(11, b"tbl ", table(1, 2, 2, &titled, &[])),
        Para::new().control(11, b"tbl ", table(1, 2, 1, &list, &[])),
        Para::new().control(11, b"tbl ", table(1, 2, 2, &side, &[])),
    ]);
    let grid = "| p | q |\n| --- | --- |\n| r | s |\n";
    assert!(
        text.starts_with(&format!(
            "title\n\nlead\n\n{grid}\ntail\n\nbox\n\n{grid}\none\n\ntwo\n\n| label |"
        )),
        "{text}"
    );
}

#[test]
fn a_table_of_one_column_under_a_header_row_stays_a_table() {
    let names = vec![
        cell(0, 0, "name").header(),
        cell(1, 0, "Kim"),
        cell(2, 0, "Lee"),
    ];
    let text = plain(&[Para::new().control(11, b"tbl ", table(1, 3, 1, &names, &[]))]);
    assert_eq!(text, "| name |\n| --- |\n| Kim |\n| Lee |\n");
}

#[test]
fn a_table_of_one_cell_is_written_as_its_content() {
    let nested = vec![
        cell(0, 0, "p"),
        cell(0, 1, "q"),
        cell(1, 0, "r"),
        cell(1, 1, "s"),
    ];
    let inner = Para::new().control(11, b"tbl ", table(1, 2, 2, &nested, &[]));
    let boxed = vec![cell(0, 0, "").paras(vec![
        Para::new().text("first"),
        Para::new().text("second"),
        inner,
    ])];
    let above = caption(2, 2, &[Para::new().text("title")]);
    let text = plain(&[
        Para::new().text("before"),
        Para::new().control(11, b"tbl ", table(1, 1, 1, &boxed, &above)),
        Para::new().text("after"),
    ]);
    assert_eq!(
        text,
        "before\n\ntitle\n\nfirst\n\nsecond\n\n| p | q |\n| --- | --- |\n| r | s |\n\nafter\n"
    );
}

#[test]
fn a_table_of_one_row_of_lines_is_written_as_a_line_and_a_form_header_is_not() {
    let titled = vec![cell(0, 0, "2"), cell(0, 1, ""), cell(0, 2, "Plan")];
    let form = vec![
        cell(0, 0, "name"),
        cell(0, 1, "age"),
        cell(1, 0, ""),
        cell(1, 1, ""),
    ];
    let columns = vec![
        cell(0, 0, "").paras(vec![Para::new().text("left"), Para::new().text("more")]),
        cell(0, 1, "right"),
    ];
    let text = plain(&[
        Para::new().control(11, b"tbl ", table(1, 1, 3, &titled, &[])),
        Para::new().control(11, b"tbl ", table(1, 1, 2, &columns, &[])),
        Para::new().control(11, b"tbl ", table(1, 2, 2, &form, &[])),
    ]);
    assert_eq!(
        text,
        "2 Plan\n\n| left<br>more | right |\n| --- | --- |\n\n| name | age |\n| --- | --- |\n"
    );
}

#[test]
fn an_equation_in_a_line_of_boxes_or_a_box_in_a_sentence_is_inline_math() {
    let choices = vec![
        cell(0, 0, "1"),
        cell(0, 1, "").paras(vec![Para::new().control(11, b"eqed", equation(1, "a+b"))]),
    ];
    let boxed =
        vec![cell(0, 0, "").paras(vec![Para::new().control(11, b"eqed", equation(1, "c"))])];
    let text = plain(&[
        Para::new().control(11, b"tbl ", table(1, 1, 2, &choices, &[])),
        Para::new()
            .text("see ")
            .control(11, b"tbl ", in_line_table(1, &boxed))
            .text(" end"),
    ]);
    assert_eq!(text, "1 $a+b$\n\nsee $c$ end\n");
}

#[test]
fn a_caption_number_is_written_as_digits() {
    let cells = vec![cell(0, 0, "a")];
    let caption_paras =
        Para::new()
            .text("Table ")
            .control(18, b"atno", crate::fixture::auto_number(1, 4, 7));
    let below = caption(2, 3, &[caption_paras]);
    let text = plain(&[Para::new().control(11, b"tbl ", table(1, 1, 1, &cells, &below))]);
    assert!(text.ends_with("Table 7\n"), "{text}");
}

#[test]
fn a_caption_number_takes_the_emphasis_of_its_place() {
    let para = Para::new()
        .run(1)
        .text("Table ")
        .control(18, b"atno", crate::fixture::auto_number(1, 4, 7))
        .text(" title");
    assert_eq!(styled(&[0, BOLD], &[para]), "**Table 7 title**\n");
}

#[test]
fn notes_are_numbered_in_order_of_reference_and_defined_at_the_end() {
    let first = Para::new()
        .text("one")
        .control(
            17,
            b"fn  ",
            note(1, b"fn  ", &[Para::new().text("first note")]),
        )
        .text(" two")
        .control(
            17,
            b"en  ",
            note(1, b"en  ", &[Para::new().text("second note")]),
        );
    assert_eq!(
        plain(&[first]),
        "one[^1] two[^2]\n\n[^1]: first note\n[^2]: second note\n"
    );
}

#[test]
fn a_note_leaves_out_its_own_automatic_number() {
    let inside = Para::new()
        .control(18, b"atno", crate::fixture::auto_number(3, 1, 1))
        .text(" text");
    let para = Para::new()
        .text("x")
        .control(17, b"fn  ", note(1, b"fn  ", &[inside]));
    assert_eq!(plain(&[para]), "x[^1]\n\n[^1]: text\n");
}

#[test]
fn a_note_in_a_cell_is_numbered_in_reading_order() {
    let in_cell = Para::new().text("c").control(
        17,
        b"fn  ",
        note(1, b"fn  ", &[Para::new().text("cell note")]),
    );
    let cells = vec![
        cell(0, 0, "").paras(vec![in_cell]),
        cell(0, 1, "d"),
        cell(1, 0, "e"),
        cell(1, 1, "f"),
    ];
    let table = Para::new().control(11, b"tbl ", table(1, 2, 2, &cells, &[]));
    let after = Para::new().text("after").control(
        17,
        b"fn  ",
        note(1, b"fn  ", &[Para::new().text("later")]),
    );
    let text = plain(&[table, after]);
    assert!(text.contains("| c[^1] | d |"), "{text}");
    assert!(text.contains("after[^2]"), "{text}");
}

fn link(target: &str, text: &str) -> Para {
    Para::new()
        .text("see ")
        .control(3, b"%hlk", field(1, b"%hlk", target))
        .text(text)
        .field_end()
}

#[test]
fn a_hyperlink_field_becomes_a_link_to_its_target() {
    assert_eq!(
        plain(&[link("http\\://example.com/a;1;0;0;", "here")]),
        "see [here](http://example.com/a)\n"
    );
}

#[test]
fn a_run_in_a_hyperlink_has_no_underline() {
    let mut shapes = Shapes::plain();
    shapes.char_shapes = vec![char_shape(0), char_shape(UNDERLINE)];
    let para = Para::new()
        .run(1)
        .text("a ")
        .control(3, b"%hlk", field(1, b"%hlk", "http\\://x.org;1;0;0;"))
        .text("linked")
        .field_end()
        .text(" b");
    assert_eq!(
        markdown(&shapes, &[para]),
        "<u>a</u> [linked](http://x.org) <u>b</u>\n"
    );
}

#[test]
fn a_bookmark_is_an_anchor_only_when_a_link_targets_it() {
    let target = Para::new()
        .control(22, b"bokm", bookmark(1, "chapter"))
        .text("here");
    let other = Para::new()
        .control(22, b"bokm", bookmark(1, "unused"))
        .text("there");
    let text = plain(&[link("#chapter;1;0;0;", "jump"), target, other]);
    assert_eq!(
        text,
        "see [jump](#chapter)\n\n<a id=\"chapter\"></a>here\n\nthere\n"
    );
}

#[test]
fn a_link_of_the_form_question_name_goes_to_a_bookmark_field() {
    let target = Para::new()
        .control(3, b"%bmk", crate::fixture::bookmark_field(1, " Part one"))
        .text("Part one")
        .field_end();
    let text = plain(&[link("? Part one;6;0;1;0;", "1"), target]);
    assert_eq!(
        text,
        "see [1](<#Part one>)\n\n<a id=\"Part one\"></a>Part one\n"
    );
}

#[test]
fn a_click_here_field_keeps_its_text() {
    let para = Para::new()
        .control(3, b"%clk", field(1, b"%clk", "guide"))
        .text("filled")
        .field_end();
    assert_eq!(plain(&[para]), "filled\n");
}

#[test]
fn a_click_here_field_never_filled_in_leaves_out_the_guide_it_shows() {
    let guide = |attributes: u32, command: &str, text: &str| {
        Para::new()
            .text("Name:")
            .control(
                3,
                b"%clk",
                crate::fixture::field_with(1, b"%clk", attributes, command),
            )
            .text(text)
            .field_end()
    };
    let current = "Clickhere:set:43:Direction:wstring:6: Enter HelpState:wstring:0:";
    let wide = "Clickhere:set:43:Direction:wstring:3:\u{1F600}a HelpState:wstring:0:";
    let cases = [
        (0, current, " Enter ", "Name:\n"),
        (0, "Enter\\;it;help;", "Enter;it", "Name:\n"),
        (0, wide, "\u{1F600}a", "Name:\n"),
        (0x8000, current, "Enter", "Name:Enter\n"),
        (0, current, "Kim", "Name:Kim\n"),
        (0, "Clickhere:set:20:Direction:wstring:0: ", "", "Name:\n"),
    ];
    for (attributes, command, text, expected) in cases {
        assert_eq!(
            plain(&[guide(attributes, command, text)]),
            expected,
            "{command}"
        );
    }
}

#[test]
fn an_unclosed_hyperlink_still_ends_with_its_paragraph() {
    let para = Para::new()
        .control(3, b"%hlk", field(1, b"%hlk", "http\\://x.org;1;0;0;"))
        .text("open");
    assert_eq!(plain(&[para]), "[open](http://x.org)\n");
}

fn picture_shapes() -> Shapes {
    let mut shapes = Shapes::plain();
    shapes.bin_data = vec![bin_data("png", 1), bin_data("jpg", 2)];
    shapes
}

#[test]
fn a_picture_is_an_image_of_its_binary_item_with_its_description_as_alt() {
    let para = Para::new().control(11, b"gso ", picture(1, "a cat\r\nsitting", 2, &[]));
    assert_eq!(
        markdown(&picture_shapes(), &[para]),
        "![a cat sitting](BinData/BIN0002.jpg)\n"
    );
}

#[test]
fn a_picture_without_a_description_has_empty_alt() {
    let para = Para::new().control(11, b"gso ", picture(1, "", 1, &[]));
    assert_eq!(
        markdown(&picture_shapes(), &[para]),
        "![](BinData/BIN0001.png)\n"
    );
}

#[test]
fn a_picture_of_a_missing_item_has_no_target() {
    let para = Para::new().control(11, b"gso ", picture(1, "x", 9, &[]));
    assert_eq!(markdown(&picture_shapes(), &[para]), "![x]()\n");
}

#[test]
fn a_picture_caption_goes_by_its_side() {
    let above = caption(2, 2, &[Para::new().text("Figure")]);
    let para = Para::new().control(11, b"gso ", picture(1, "p", 1, &above));
    assert_eq!(
        markdown(&picture_shapes(), &[para]),
        "Figure\n\n![p](BinData/BIN0001.png)\n"
    );
}

#[test]
fn the_text_of_a_text_box_follows_the_paragraph_that_holds_it() {
    let para = Para::new().text("before").control(
        11,
        b"gso ",
        text_box(1, &[Para::new().text("inside"), Para::new().text("more")]),
    );
    assert_eq!(plain(&[para]), "before\n\ninside\n\nmore\n");
}

#[test]
fn a_box_that_floats_above_the_first_line_of_its_paragraph_comes_before_the_paragraph() {
    let holder = |edge: u32, offset: i32| {
        Para::new().text("body").lines(&[(5000, 0)]).control(
            11,
            b"gso ",
            floating_text_box(1, &[Para::new().text("box")], edge, offset, 1000),
        )
    };
    assert_eq!(plain(&[holder(1, 4000)]), "box\n\nbody\n");
    assert_eq!(plain(&[holder(1, 4500)]), "body\n\nbox\n");
    assert_eq!(plain(&[holder(2, -1000)]), "box\n\nbody\n");
    assert_eq!(plain(&[holder(2, 0)]), "body\n\nbox\n");
}

#[test]
fn a_box_in_a_paragraph_that_runs_onto_another_page_stays_after_it() {
    let para = Para::new()
        .text("body")
        .lines(&[(5000, 0), (0, 0)])
        .control(
            11,
            b"gso ",
            floating_text_box(1, &[Para::new().text("box")], 1, 0, 1000),
        );
    assert_eq!(plain(&[para]), "body\n\nbox\n");
}

#[test]
fn a_moved_box_keeps_the_numbers_of_its_notes_in_source_order() {
    let noted = |text: &str| {
        Para::new()
            .text(text)
            .control(17, b"fn  ", note(1, b"fn  ", &[Para::new().text(text)]))
    };
    let para = noted("body").lines(&[(5000, 0)]).control(
        11,
        b"gso ",
        floating_text_box(1, &[noted("box")], 1, 0, 1000),
    );
    assert_eq!(
        plain(&[para]),
        "box[^2]\n\nbody[^1]\n\n[^1]: body\n[^2]: box\n"
    );
}

fn table_over_pages(cells: &[crate::fixture::Cell], attributes: u32) -> String {
    let rows = u16::try_from(cells.len()).unwrap();
    plain(&[
        Para::new().control(2, b"secd", section_with_paper(1, 10000, 0, 0)),
        Para::new().lines(&[(1000, 0)]).control(
            11,
            b"tbl ",
            split_table(1, rows, cells, attributes),
        ),
        Para::new().text("after").lines(&[(500, 0)]),
    ])
}

fn rows_of(count: u16, height: u32) -> Vec<crate::fixture::Cell> {
    (0..count)
        .map(|row| cell(row, 0, &format!("r{row}")).height(height))
        .collect()
}

fn page_of_after(markdown: &str) -> &str {
    let at = markdown.find("\n\nafter").unwrap();
    let start = markdown[..at].rfind("<!-- page ").unwrap();
    &markdown[start..at]
}

#[test]
fn a_table_split_between_rows_passes_the_pages_its_rows_fill() {
    assert_eq!(
        page_of_after(&table_over_pages(&rows_of(6, 4000), 2)),
        "<!-- page 3 -->"
    );
}

fn rows_laid_out(count: u16, line_height: i32) -> Vec<crate::fixture::Cell> {
    (0..count)
        .map(|row| {
            cell(row, 0, "").height(1000).paras(vec![
                Para::new()
                    .text(&format!("r{row}"))
                    .line_height(line_height),
            ])
        })
        .collect()
}

#[test]
fn a_row_whose_lines_reach_below_its_stored_height_takes_the_height_of_its_lines() {
    assert_eq!(
        page_of_after(&table_over_pages(&rows_laid_out(6, 4000), 2)),
        "<!-- page 3 -->"
    );
}

#[test]
fn a_cell_with_its_own_margins_adds_them_to_the_height_of_its_lines() {
    let cells: Vec<_> = rows_laid_out(6, 3000)
        .into_iter()
        .map(|cell| cell.margins(500, 500))
        .collect();
    assert_eq!(
        page_of_after(&table_over_pages(&cells, 2)),
        "<!-- page 3 -->"
    );
}

#[test]
fn a_table_that_repeats_its_header_rows_fills_fewer_rows_on_each_later_page() {
    let mut cells = rows_of(6, 4000);
    cells[0] = cell(0, 0, "head").height(4000).header();
    assert_eq!(
        page_of_after(&table_over_pages(&cells, 2 | 4)),
        "<!-- page 5 -->"
    );
}

#[test]
fn a_table_split_anywhere_splits_a_row_taller_than_a_page() {
    assert_eq!(
        page_of_after(&table_over_pages(
            &[cell(0, 0, "r0").height(25000).paras(vec![
                Para::new().text("a"),
                Para::new().text("b"),
                Para::new().text("c"),
            ])],
            1
        )),
        "<!-- page 3 -->"
    );
}

#[test]
fn a_table_split_between_rows_moves_a_row_taller_than_a_page_to_the_next_page_and_splits_it() {
    assert_eq!(
        page_of_after(&table_over_pages(
            &[cell(0, 0, "r0").height(25000).paras(vec![
                Para::new().text("a"),
                Para::new().text("b"),
                Para::new().text("c"),
            ])],
            2
        )),
        "<!-- page 4 -->"
    );
}

#[test]
fn a_cell_whose_lines_start_over_on_a_new_page_counts_the_lines_on_every_page() {
    let lines = [(0, 0), (8000, 0), (0, 0), (8000, 0), (0, 0), (8000, 0)];
    assert_eq!(
        page_of_after(&table_over_pages(
            &[cell(0, 0, "")
                .height(1000)
                .paras(vec![Para::new().text("a").lines(&lines).line_height(1500),])],
            1
        )),
        "<!-- page 3 -->"
    );
}

#[test]
fn a_table_passes_no_more_pages_than_its_cells_have_lines() {
    assert_eq!(
        page_of_after(&table_over_pages(&rows_of(1, 25000), 1)),
        "<!-- page 2 -->"
    );
}

#[test]
fn rows_that_only_merged_cells_fill_count_the_height_of_those_cells() {
    let cells = vec![
        cell(0, 0, "a").height(4000),
        cell(1, 0, "b").height(12000).span(3, 1),
        cell(4, 0, "c").height(4000),
    ];
    assert_eq!(
        page_of_after(&table_over_pages(&cells, 1)),
        "<!-- page 3 -->"
    );
}

#[test]
fn a_merged_cell_that_starts_below_the_first_row_of_its_group_counts_the_rows_above_it() {
    let cells = vec![
        cell(0, 0, "a").height(4000),
        cell(1, 0, "p").height(3000),
        cell(1, 1, "q").height(3000).span(2, 1),
        cell(2, 0, "r").height(9000).span(2, 1),
        cell(4, 0, "c").height(4000),
    ];
    assert_eq!(
        page_of_after(&table_over_pages(&cells, 1)),
        "<!-- page 3 -->"
    );
}

#[test]
fn a_table_never_split_passes_no_page_inside_it() {
    assert_eq!(
        page_of_after(&table_over_pages(&rows_of(6, 4000), 0)),
        "<!-- page 2 -->"
    );
}

#[test]
fn a_box_set_down_from_the_paper_counts_the_margins_above_the_body() {
    let holder = |offset: i32| {
        vec![
            Para::new().control(2, b"secd", section_with_page(1, 2000, 1000)),
            Para::new().text("body").lines(&[(5000, 0)]).control(
                11,
                b"gso ",
                floating_text_box(1, &[Para::new().text("box")], 0, offset, 1000),
            ),
        ]
    };
    assert_eq!(plain(&holder(7000)), "box\n\nbody\n");
    assert_eq!(plain(&holder(7500)), "body\n\nbox\n");
}

#[test]
fn a_box_in_a_line_numbers_the_notes_of_its_text_before_those_of_its_caption() {
    let noted = |text: &str| {
        Para::new()
            .text(text)
            .control(17, b"fn  ", note(1, b"fn  ", &[Para::new().text(text)]))
    };
    let caption = caption(2, 3, &[noted("cap")]);
    let boxed = crate::fixture::captioned_in_line_text_box(1, &[noted("body")], &caption);
    let para = Para::new()
        .text("all ")
        .control(11, b"gso ", boxed)
        .text(" here");
    assert_eq!(
        plain(&[para]),
        "all  here\n\nbody[^1]\n\ncap[^2]\n\n[^1]: body\n[^2]: cap\n"
    );
}

#[test]
fn a_text_box_set_in_a_line_of_text_is_written_in_that_line() {
    let boxed = |paras: &[Para]| crate::fixture::in_line_text_box(1, paras);
    let para = Para::new()
        .text("all ")
        .control(11, b"gso ", boxed(&[Para::new().text("word")]))
        .text(" here");
    assert_eq!(plain(&[para]), "all word here\n");
    let two = Para::new()
        .text("all ")
        .control(
            11,
            b"gso ",
            boxed(&[Para::new().text("one"), Para::new().text("two")]),
        )
        .text(" here");
    assert_eq!(plain(&[two]), "all  here\n\none\n\ntwo\n");
    let at_end = Para::new()
        .text("end ")
        .control(11, b"gso ", boxed(&[Para::new().text("word")]));
    assert_eq!(plain(&[at_end]), "end\n\nword\n");
}

#[test]
fn a_group_gives_the_pictures_and_text_of_its_members() {
    let members = vec![
        picture_component(3, 1),
        rectangle_component(3, &[Para::new().text("label")]),
        picture_component(3, 2),
    ];
    let para = Para::new().control(11, b"gso ", group(1, &members));
    assert_eq!(
        markdown(&picture_shapes(), &[para]),
        "![](BinData/BIN0001.png)![](BinData/BIN0002.jpg)\n\nlabel\n"
    );
}

#[test]
fn an_equation_in_a_line_of_text_is_inline_math() {
    let para = Para::new()
        .text("so ")
        .control(11, b"eqed", equation(1, "x over y"))
        .text(" holds");
    assert_eq!(plain(&[para]), "so $\\frac{x}{y}$ holds\n");
}

#[test]
fn an_equation_alone_in_its_paragraph_is_display_math() {
    let para = Para::new()
        .text(" ")
        .control(11, b"eqed", equation(1, "a+b"))
        .text("  ");
    assert_eq!(plain(&[para]), "$$\na+b\n$$\n");
}

#[test]
fn two_equations_or_an_equation_with_text_stay_inline() {
    let two =
        Para::new()
            .control(11, b"eqed", equation(1, "a"))
            .control(11, b"eqed", equation(1, "b"));
    assert_eq!(plain(&[two]), "$a$ $b$\n");
}

#[test]
fn an_empty_equation_leaves_nothing() {
    let para = Para::new()
        .text("x")
        .control(11, b"eqed", equation(1, "  "));
    assert_eq!(plain(&[para]), "x\n");
}

fn memo_list(number: u32, text: &str) -> Vec<u8> {
    let mut records = crate::fixture::record(0x5D, 1, &number.to_le_bytes());
    records.extend(crate::fixture::list_header(1, 1, &[]));
    records.extend(crate::fixture::paragraphs(1, &[Para::new().text(text)]));
    records
}

fn memo_field(number: &str) -> Vec<u8> {
    let command = format!("MEMO/65535/{number}/0/0/Lee/\\;;");
    crate::fixture::field_with(1, b"%unk", 0x8001, &command)
}

#[test]
fn a_memo_is_a_comment_after_the_text_it_marks_with_its_author() {
    let memo = memo_list;
    let field = |number: u32| memo_field(&number.to_string());
    let first = Para::new()
        .text("see ")
        .control(3, b"%%me", field(1))
        .text("here")
        .field_end()
        .text(" and ")
        .control(3, b"%%me", field(1))
        .text("again")
        .field_end()
        .control(3, b"%%me", field(9))
        .text(" now")
        .field_end();
    let last = Para::new().text("end").records(memo(1, "check"));
    assert_eq!(
        plain(&[first, last]),
        "see here[^c1] and again[^c1] now\n\nend\n\n[^c1]: **Lee** check\n"
    );
}

#[test]
fn a_hidden_comment_is_a_comment_where_it_sits() {
    let hidden = crate::fixture::note(1, b"tcmt", &[Para::new().text("secret")]);
    let para = Para::new().text("shown").control(15, b"tcmt", hidden);
    assert_eq!(plain(&[para]), "shown[^c1]\n\n[^c1]: secret\n");
}

#[test]
fn pages_are_marked_where_the_layout_starts_one() {
    let paras = vec![
        Para::new().page_start().text("one"),
        Para::new().text("still one"),
        Para::new().page_start().text("two"),
        Para::new().divide(4).text("three"),
    ];
    assert_eq!(
        plain(&paras),
        "<!-- page 1 -->\n\none\n\nstill one\n\n<!-- page 2 -->\n\ntwo\n\n<!-- page 3 -->\n\nthree\n"
    );
}

#[test]
fn a_document_of_one_page_has_no_page_marker() {
    assert_eq!(plain(&[Para::new().page_start().text("only")]), "only\n");
}

#[test]
fn a_paragraph_shape_that_breaks_the_page_starts_a_page() {
    let mut shapes = Shapes::plain();
    shapes.para_shapes = vec![para_shape(0, 0, 0), para_shape_with(0, 0, 0, 1 << 19)];
    let paras = vec![Para::new().text("a"), Para::new().shape(1).text("b")];
    assert_eq!(
        markdown(&shapes, &paras),
        "<!-- page 1 -->\n\na\n\n<!-- page 2 -->\n\nb\n"
    );
}

#[test]
fn a_second_section_starts_a_page() {
    let shapes = Shapes::plain();
    let file = crate::fixture::hwp(
        &shapes,
        &[
            crate::fixture::paragraphs(0, &[Para::new().text("s1")]),
            crate::fixture::paragraphs(0, &[Para::new().text("s2")]),
        ],
    );
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "<!-- page 1 -->\n\ns1\n\n<!-- page 2 -->\n\ns2\n"
    );
}

#[test]
fn markdown_syntax_in_the_text_is_escaped() {
    assert_eq!(
        plain(&[Para::new().text("1. not a list *star* [x] #")]),
        "1\\. not a list \\*star\\* \\[x\\] #\n"
    );
}

#[test]
fn a_ruby_control_is_text_with_its_reading_above() {
    let para = Para::new()
        .text("a ")
        .control(23, b"tdut", ruby(1, "\u{6F22}\u{5B57}", "kanji"))
        .text(" b");
    assert_eq!(
        plain(&[para]),
        "a <ruby>\u{6F22}\u{5B57}<rt>kanji</rt></ruby> b\n"
    );
}

#[test]
fn a_ruby_control_with_only_one_side_is_plain_text() {
    let only_base = Para::new().control(23, b"tdut", ruby(1, "base", ""));
    let only_reading = Para::new().control(23, b"tdut", ruby(1, "", "guide"));
    assert_eq!(plain(&[only_base, only_reading]), "base\n\nguide\n");
}

#[test]
fn ruby_text_is_escaped() {
    let para = Para::new().control(23, b"tdut", ruby(1, "a<b", "*c"));
    assert_eq!(plain(&[para]), "<ruby>a\\<b<rt>\\*c</rt></ruby>\n");
}

#[test]
fn overlapping_characters_are_written_in_their_frame() {
    let para = Para::new()
        .text("no. ")
        .control(23, b"tcps", overlap(1, "\u{25EF}12", 1))
        .text(", ")
        .control(23, b"tcps", overlap(1, "\u{F0289}\u{F0294}", 1))
        .text(", ")
        .control(23, b"tcps", overlap(1, "\u{25B3}12", 5))
        .text(".");
    assert_eq!(plain(&[para]), "no. \u{246B}, \u{246B}, 12.\n");
}

#[test]
fn blanks_around_overlapping_characters_are_dropped() {
    let para = Para::new()
        .text("a")
        .control(23, b"tcps", overlap(1, "\u{3000}12", 0))
        .text("b")
        .control(23, b"tcps", overlap(1, "\u{3000}", 0))
        .text("c");
    assert_eq!(plain(&[para]), "a12bc\n");
}

fn picture_alt(description: &str) -> String {
    let para = Para::new().control(11, b"gso ", picture(1, description, 0, &[]));
    plain(&[para])
}

#[test]
fn the_description_hancom_writes_by_itself_is_not_alt_text() {
    let korean = "\u{ADF8}\u{B9BC}\u{C785}\u{B2C8}\u{B2E4}.";
    assert_eq!(picture_alt(korean), "");
    let with_lines = format!(
        "{korean}\r\n\u{C6D0}\u{BCF8} \u{ADF8}\u{B9BC}\u{C758} \u{C774}\u{B984}: a.jpg\r\nF-stop : 2.8"
    );
    assert_eq!(picture_alt(&with_lines), "");
    let joined = format!("{korean}name: a.bmpsize: 3pixel");
    assert_eq!(picture_alt(&joined), "");
    assert_eq!(
        picture_alt("This is Picture.\r\nOriginal Picture Name: a.png"),
        ""
    );
}

#[test]
fn a_description_the_author_wrote_stays_alt_text() {
    let korean = "\u{ADF8}\u{B9BC}\u{C785}\u{B2C8}\u{B2E4}.";
    assert_eq!(picture_alt("a cat"), "![a cat]()\n");
    assert_eq!(
        picture_alt(&format!("{korean} a logo")),
        format!("![{korean} a logo]()\n")
    );
    assert_eq!(
        picture_alt(&format!("{korean}\r\na logo of the firm")),
        format!("![{korean} a logo of the firm]()\n")
    );
}

fn reference(target: &str, text: &str) -> Para {
    Para::new()
        .control(3, b"%xrf", field(1, b"%xrf", target))
        .text(text)
        .field_end()
}

#[test]
fn a_link_to_a_paragraph_by_its_id_lands_on_an_anchor_in_that_paragraph() {
    let text = plain(&[
        link("?#645989673;0;1;0;", "jump"),
        Para::new().id(7).text("other"),
        Para::new().id(645_989_673).text("target"),
    ]);
    assert_eq!(
        text,
        "see [jump](#para-645989673)\n\nother\n\n<a id=\"para-645989673\"></a>target\n"
    );
}

#[test]
fn a_link_to_a_paragraph_that_is_not_there_keeps_only_its_text() {
    let text = plain(&[link("?#99;0;1;0;", "jump"), Para::new().id(7).text("other")]);
    assert_eq!(text, "see jump\n\nother\n");
}

#[test]
fn a_cross_reference_links_to_its_paragraph() {
    let text = plain(&[
        reference("?#12;0;1;1;0;", "see 3"),
        Para::new().id(12).text("three"),
    ]);
    assert_eq!(text, "[see 3](#para-12)\n\n<a id=\"para-12\"></a>three\n");
}

#[test]
fn only_the_first_paragraph_with_an_id_takes_the_anchor() {
    let text = plain(&[
        link("?#5;0;1;0;", "jump"),
        Para::new().id(5).text("first"),
        Para::new().id(5).text("second"),
    ]);
    assert_eq!(
        text,
        "see [jump](#para-5)\n\n<a id=\"para-5\"></a>first\n\nsecond\n"
    );
}

#[test]
fn a_link_to_a_bookmark_that_is_not_there_keeps_only_its_text() {
    assert_eq!(plain(&[link("#nowhere;1;0;0;", "jump")]), "see jump\n");
}

#[test]
fn a_link_target_that_is_no_web_or_mail_address_keeps_only_its_text() {
    for target in [
        "javascript\\:goMain()\\;;1;0;0;",
        "2007;1;0;0;",
        "?;0;0;0;",
        "..\\file.hwp;1;0;0;",
        "data\\:text/html,x;1;0;0;",
    ] {
        assert_eq!(plain(&[link(target, "here")]), "see here\n", "{target}");
    }
}

#[test]
fn mail_and_bare_web_addresses_stay_links() {
    assert_eq!(
        plain(&[link("mailto\\:a@b.org;1;0;0;", "mail")]),
        "see [mail](mailto:a@b.org)\n"
    );
    assert_eq!(
        plain(&[link("www.example.org;1;0;0;", "web")]),
        "see [web](http://www.example.org)\n"
    );
}

#[test]
fn the_qualifier_after_a_bar_is_not_part_of_the_address() {
    assert_eq!(
        plain(&[link("www.daum.net|-;1;0;0", "web")]),
        "see [web](http://www.daum.net)\n"
    );
    assert_eq!(
        plain(&[link("http\\://x.org/a|frame;1;0;0;", "web")]),
        "see [web](http://x.org/a)\n"
    );
}

#[test]
fn an_escaped_bar_stays_in_the_address() {
    assert_eq!(
        plain(&[link("http\\://x.org/a\\|b;1;0;0;", "web")]),
        "see [web](http://x.org/a|b)\n"
    );
}

fn emphasised_outline() -> Shapes {
    let mut shapes = outline_shapes();
    shapes.char_shapes = vec![
        char_shape(0),
        char_shape(BOLD),
        char_shape(BOLD | ITALIC | UNDERLINE),
        char_shape(STRIKE | BOLD),
    ];
    shapes
}

#[test]
fn emphasis_over_the_whole_heading_is_dropped() {
    let paras = with_outline(vec![
        Para::new().shape(1).run(1).text("Whole"),
        Para::new().shape(1).run(2).text("All three"),
    ]);
    assert_eq!(
        markdown(&emphasised_outline(), &paras),
        "# 1. Whole\n\n# 2. All three\n"
    );
}

#[test]
fn emphasis_over_part_of_a_heading_stays() {
    let paras = with_outline(vec![
        Para::new().shape(1).run(0).text("One ").run(1).text("part"),
        Para::new()
            .shape(1)
            .run(1)
            .text("Bold ")
            .run(2)
            .text("and more"),
    ]);
    assert_eq!(
        markdown(&emphasised_outline(), &paras),
        "# 1. One **part**\n\n# 2. Bold *<u>and more</u>*\n"
    );
}

#[test]
fn a_struck_heading_stays_struck_but_loses_its_bold() {
    let paras = with_outline(vec![Para::new().shape(1).run(3).text("Gone")]);
    assert_eq!(markdown(&emphasised_outline(), &paras), "# 1. ~~Gone~~\n");
}

#[test]
fn a_blank_run_does_not_keep_the_emphasis_of_a_heading() {
    let paras = with_outline(vec![
        Para::new()
            .shape(1)
            .run(1)
            .text("Bold")
            .run(0)
            .text(" ")
            .run(1)
            .text("again"),
    ]);
    assert_eq!(markdown(&emphasised_outline(), &paras), "# 1. Bold again\n");
}

#[test]
fn a_heading_in_a_table_cell_keeps_its_emphasis_since_no_heading_mark_is_written() {
    let cells = [
        crate::fixture::cell(0, 0, "x").paras(vec![Para::new().shape(1).run(1).text("Whole")]),
        crate::fixture::cell(0, 1, "y"),
        crate::fixture::cell(1, 0, "z"),
        crate::fixture::cell(1, 1, "w"),
    ];
    let paras = with_outline(vec![Para::new().control(
        11,
        b"tbl ",
        table(1, 2, 2, &cells, &[]),
    )]);
    assert_eq!(
        markdown(&emphasised_outline(), &paras),
        "| 1. **Whole** | y |\n| --- | --- |\n| z | w |\n"
    );
}

#[test]
fn emphasis_over_the_body_text_stays() {
    let paras = vec![Para::new().run(1).text("Whole")];
    assert_eq!(markdown(&emphasised_outline(), &paras), "**Whole**\n");
}

fn toc_shapes() -> Shapes {
    let mut shapes = Shapes::plain();
    shapes.char_shapes = vec![char_shape(0), char_shape(BOLD)];
    shapes
        .styles
        .push(style("\u{CC28}\u{B840} 1", "TOC 1", 0, 0));
    shapes
        .styles
        .push(style("\u{CC28}\u{B840} 2", "TOC 2", 0, 0));
    shapes.styles.push(style(
        "\u{CC28}\u{B840} \u{C81C}\u{BAA9}",
        "TOC Heading",
        0,
        0,
    ));
    shapes.styles.push(style("\u{BAA9}\u{CC28}1.1", "", 0, 0));
    shapes
}

fn entry(style: u8, title: &str, page: &str) -> Para {
    Para::new()
        .style(style)
        .text(title)
        .inline_control(9)
        .text(page)
}

#[test]
fn table_of_contents_entries_are_a_nested_list_without_their_tab_and_page() {
    let paras = vec![
        Para::new().style(3).text("Contents"),
        entry(1, "First", "1"),
        entry(2, "Sub", "2"),
        entry(2, "Another", "iv"),
        entry(1, "Second", "9"),
    ];
    assert_eq!(
        markdown(&toc_shapes(), &paras),
        "Contents\n\n- First\n  - Sub\n  - Another\n- Second\n"
    );
}

#[test]
fn a_table_of_contents_entry_drops_its_covering_emphasis() {
    let paras = vec![
        Para::new().style(1).run(1).text("Bold title"),
        Para::new()
            .style(1)
            .run(0)
            .text("Part ")
            .run(1)
            .text("bold"),
    ];
    assert_eq!(
        markdown(&toc_shapes(), &paras),
        "- Bold title\n- Part **bold**\n"
    );
}

#[test]
fn a_table_of_contents_entry_in_a_table_cell_is_a_list_and_drops_its_emphasis() {
    let cells = [
        crate::fixture::cell(0, 0, "x").paras(vec![Para::new().style(1).run(1).text("Bold title")]),
        crate::fixture::cell(0, 1, "y"),
    ];
    let paras = vec![Para::new().control(11, b"tbl ", table(1, 1, 2, &cells, &[]))];
    let text = markdown(&toc_shapes(), &paras);
    assert!(
        text.contains("Bold title") && !text.contains("**"),
        "{text}"
    );
}

#[test]
fn a_table_of_contents_entry_linked_to_its_heading_keeps_the_link_on_its_title() {
    let linked = Para::new()
        .style(1)
        .control(3, b"%hlk", field(1, b"%hlk", "?#40;0;1;0;"))
        .run(1)
        .text("Title")
        .inline_control(9)
        .text("12")
        .field_end();
    let heading = Para::new().id(40).text("Title");
    assert_eq!(
        markdown(&toc_shapes(), &[linked, heading]),
        "- [Title](#para-40)\n\n<a id=\"para-40\"></a>Title\n"
    );
}

#[test]
fn a_page_number_that_alone_is_linked_moves_its_link_to_the_title() {
    let entry = Para::new()
        .style(1)
        .text("Title")
        .inline_control(9)
        .control(3, b"%hlk", field(1, b"%hlk", "?#41;0;1;0;"))
        .text("12")
        .field_end();
    let heading = Para::new().id(41).text("Title");
    assert_eq!(
        markdown(&toc_shapes(), &[entry, heading]),
        "- [Title](#para-41)\n\n<a id=\"para-41\"></a>Title\n"
    );
}

#[test]
fn text_after_the_last_tab_that_is_no_page_number_stays() {
    let paras = vec![entry(1, "Left", "right words")];
    assert_eq!(markdown(&toc_shapes(), &paras), "- Left\tright words\n");
}

#[test]
fn a_style_that_only_resembles_a_table_of_contents_style_is_body_text() {
    let paras = vec![
        Para::new().style(4).text("Plain"),
        Para::new().style(3).text("Heading"),
    ];
    assert_eq!(markdown(&toc_shapes(), &paras), "Plain\n\nHeading\n");
}

#[test]
fn bold_over_a_whole_table_of_contents_entry_is_dropped() {
    let paras = vec![
        Para::new()
            .style(1)
            .run(1)
            .text("Bold")
            .inline_control(9)
            .text("3"),
    ];
    assert_eq!(markdown(&toc_shapes(), &paras), "- Bold\n");
}

fn running(name: &[u8; 4], pages: u32, paras: &[Para]) -> Vec<u8> {
    let mut tail = pages.to_le_bytes().to_vec();
    tail.extend([0u8; 10]);
    let mut out = crate::fixture::control_header(1, name, &tail);
    out.extend(crate::fixture::list_header(2, paras.len(), &[0u8; 20]));
    out.extend(crate::fixture::paragraphs(2, paras));
    out
}

fn with_header(pages: u32, text: &str) -> Para {
    Para::new()
        .control(
            16,
            b"head",
            running(b"head", pages, &[Para::new().text(text)]),
        )
        .text("body")
}

fn with_footer(pages: u32, paras: &[Para]) -> Para {
    Para::new()
        .control(16, b"foot", running(b"foot", pages, paras))
        .text("body")
}

#[test]
fn a_header_shows_above_the_page_and_a_footer_below_it() {
    let para = with_header(0, "running head").control(
        16,
        b"foot",
        running(b"foot", 0, &[Para::new().text("running foot")]),
    );
    assert_eq!(
        plain(&[para]),
        "<!-- header -->\nrunning head\n<!-- /header -->\n\nbody\n\n<!-- footer -->\nrunning foot\n<!-- /footer -->\n"
    );
}

#[test]
fn a_header_shows_on_every_page_after_the_page_that_holds_it() {
    let paras = vec![
        Para::new().text("front"),
        with_header(0, "head").page_start(),
        Para::new().page_start().text("last"),
    ];
    let text = plain(&paras);
    assert_eq!(text.matches("<!-- header -->").count(), 2, "{text}");
    assert!(text.starts_with("<!-- page 1 -->\n\nfront\n"), "{text}");
}

#[test]
fn a_header_set_on_a_page_shows_on_that_page_too() {
    let paras = vec![
        Para::new().page_start().text("one"),
        Para::new().page_start().text("two"),
        with_header(0, "head"),
    ];
    let text = plain(&paras);
    assert_eq!(text.matches("<!-- header -->").count(), 1, "{text}");
    assert!(
        text.contains("<!-- page 2 -->\n\n<!-- header -->\nhead\n<!-- /header -->\n\ntwo"),
        "{text}"
    );
}

#[test]
fn a_later_header_replaces_an_earlier_one() {
    let paras = vec![
        with_header(0, "old").page_start(),
        with_header(0, "new").page_start(),
    ];
    let text = plain(&paras);
    assert!(text.contains("old"), "{text}");
    assert!(text.contains("new"), "{text}");
    let second = text.split("<!-- page 2 -->").nth(1).unwrap_or_default();
    assert!(!second.contains("old"), "{text}");
}

#[test]
fn headers_for_even_and_odd_pages_are_kept_apart() {
    let paras = vec![
        with_header(2, "odd head").page_start(),
        with_header(1, "even head"),
        Para::new().page_start().text("two"),
        Para::new().page_start().text("three"),
    ];
    let text = plain(&paras);
    let pages: Vec<&str> = text.split("<!-- page ").skip(1).collect();
    assert!(pages[0].contains("odd head"), "{text}");
    assert!(pages[1].contains("even head"), "{text}");
    assert!(pages[2].contains("odd head"), "{text}");
}

#[test]
fn the_page_number_of_a_footer_is_the_number_of_its_page() {
    let footer = Para::new()
        .text("Page ")
        .control(18, b"atno", crate::fixture::auto_number(1, 0, 1))
        .text(" of many");
    let paras = vec![
        with_footer(0, &[footer]).page_start(),
        Para::new().page_start().text("two"),
    ];
    let text = plain(&paras);
    assert!(
        text.contains("<!-- footer -->\nPage 1 of many\n<!-- /footer -->"),
        "{text}"
    );
    assert!(
        text.contains("<!-- footer -->\nPage 2 of many\n<!-- /footer -->"),
        "{text}"
    );
}

#[test]
fn a_noncharacter_in_body_or_footer_text_is_dropped_and_the_page_number_stays() {
    let footer = Para::new()
        .text("a\u{FDD0}b\u{FDEF}\u{FFFE}\u{1FFFF}c ")
        .control(18, b"atno", crate::fixture::auto_number(1, 0, 1));
    let paras = vec![
        with_footer(0, &[footer]).page_start(),
        Para::new().page_start().text("t\u{10FFFF}w\u{FDD0}o"),
    ];
    let text = plain(&paras);
    assert!(
        text.contains("<!-- footer -->\nabc 1\n<!-- /footer -->"),
        "{text}"
    );
    assert!(
        text.contains("<!-- footer -->\nabc 2\n<!-- /footer -->"),
        "{text}"
    );
    assert!(text.contains("two"), "{text}");
}

#[test]
fn a_hidden_header_is_left_out_of_the_page_that_hides_it() {
    let hide = Para::new()
        .control(
            16,
            b"pghd",
            crate::fixture::control_header(1, b"pghd", &1u32.to_le_bytes()),
        )
        .text("cover");
    let paras = vec![
        with_header(0, "head").page_start(),
        Para::new().page_start().text("two"),
        hide.page_start(),
    ];
    let text = plain(&paras);
    let pages: Vec<&str> = text.split("<!-- page ").skip(1).collect();
    assert!(pages[0].contains("head"), "{text}");
    assert!(pages[1].contains("head"), "{text}");
    assert!(!pages[2].contains("head"), "{text}");
}

#[test]
fn a_header_in_a_cell_is_not_a_header_of_the_page() {
    let inner = Para::new().control(
        16,
        b"head",
        running(b"head", 0, &[Para::new().text("inside")]),
    );
    let cell_with = cell(0, 0, "").paras(vec![inner]);
    let text = plain(&[Para::new().control(11, b"tbl ", table(1, 1, 1, &[cell_with], &[]))]);
    assert!(!text.contains("<!-- header -->"), "{text}");
}

#[test]
fn a_bookmark_in_a_header_gives_no_anchor() {
    let header = running(
        b"head",
        0,
        &[Para::new()
            .control(22, b"bokm", bookmark(1, "spot"))
            .text("head")],
    );
    let paras = vec![
        link("#spot;1;0;0;", "jump"),
        Para::new().control(16, b"head", header).text("body"),
    ];
    let text = plain(&paras);
    assert!(!text.contains("<a id"), "{text}");
    assert!(text.contains("see jump"), "{text}");
}

#[test]
fn a_check_box_shows_whether_it_is_checked_and_its_caption() {
    let on = "ButtonSet:set:77:Caption:wstring:3:yes Value:int:1 TriState:bool:0 ";
    let off = "ButtonSet:set:77:Caption:wstring:2:no Value:int:0 TriState:bool:0 ";
    let para = Para::new()
        .control(11, b"form", form(1, b"+cbt", on))
        .text(" and ")
        .control(11, b"form", form(1, b"+rbt", off));
    assert_eq!(plain(&[para]), "\u{2612} yes and \u{2610} no\n");
}

#[test]
fn an_edit_box_a_combo_box_and_a_button_show_what_they_hold() {
    let edit = "EditSet:set:172:Text:wstring:5:total MultiLine:bool:0 ";
    let combo = "ComboBoxSet:set:72:ListBoxRows:int:10 Text:wstring:3:red ListBoxWidth:int:0 ";
    let button = "ButtonSet:set:24:Caption:wstring:2:go ";
    let para = Para::new()
        .control(11, b"form", form(1, b"+edt", edit))
        .text("|")
        .control(11, b"form", form(1, b"+cob", combo))
        .text("|")
        .control(11, b"form", form(1, b"+pbt", button));
    assert_eq!(plain(&[para]), "total|red|go\n");
}

#[test]
fn an_empty_edit_box_leaves_nothing() {
    let edit = "EditSet:set:172:Text:wstring:0: MultiLine:bool:0 ";
    let para = Para::new()
        .text("a")
        .control(11, b"form", form(1, b"+edt", edit));
    assert_eq!(plain(&[para]), "a\n");
}

#[test]
fn a_wingdings_code_point_is_written_as_the_symbol_hancom_draws() {
    let para = Para::new()
        .text("\u{F0A7} item ")
        .control(23, b"tdut", ruby(1, "\u{F0FC}", "done"));
    assert_eq!(
        plain(&[para]),
        "\u{25AA} item <ruby>\u{2713}<rt>done</rt></ruby>\n"
    );
}

#[test]
fn a_field_start_without_its_own_header_takes_no_memo_header() {
    let para = Para::new()
        .text("a ")
        .control(3, b"%hlk", Vec::new())
        .text("link")
        .field_end()
        .text(" ")
        .control(3, b"%%me", memo_field("1"))
        .text("memo")
        .field_end();
    let last = Para::new().text("end").records(memo_list(1, "check"));
    assert_eq!(
        plain(&[para, last]),
        "a link memo[^c1]\n\nend\n\n[^c1]: **Lee** check\n"
    );
}

#[test]
fn a_memo_field_whose_command_gives_no_number_has_no_comment() {
    let para = Para::new()
        .control(3, b"%%me", memo_field("x"))
        .text("memo")
        .field_end();
    let last = Para::new().text("end").records(memo_list(0, "zero"));
    assert_eq!(plain(&[para, last]), "memo\n\nend\n");
}

#[test]
fn memo_numbers_count_within_their_section() {
    let section = |text: &str| {
        let para = Para::new()
            .control(3, b"%%me", memo_field("1"))
            .text("memo")
            .field_end();
        let last = Para::new().records(memo_list(1, text));
        crate::fixture::paragraphs(0, &[para, last])
    };
    let bytes = crate::fixture::hwp(&Shapes::plain(), &[section("first"), section("second")]);
    let text = crate::to_markdown(&bytes).unwrap();
    assert!(text.contains("[^c1]: **Lee** first"), "{text}");
    assert!(text.contains("[^c2]: **Lee** second"), "{text}");
}

#[test]
fn a_memo_field_finds_its_memo_in_another_section_when_its_own_has_none() {
    let field = Para::new()
        .control(3, b"%%me", memo_field("1"))
        .text("memo")
        .field_end();
    let first =
        crate::fixture::paragraphs(0, &[Para::new().text("one").records(memo_list(1, "kept"))]);
    let second = crate::fixture::paragraphs(0, &[field]);
    let bytes = crate::fixture::hwp(&Shapes::plain(), &[first, second]);
    let text = crate::to_markdown(&bytes).unwrap();
    assert!(text.contains("memo[^c1]"), "{text}");
    assert_eq!(text.matches("[^c1]: **Lee** kept").count(), 1, "{text}");
}

fn with_master_pages(attributes: u32, lists: &[&[Para]]) -> Para {
    Para::new().control(
        2,
        b"secd",
        crate::fixture::section_with_master_pages(1, attributes, lists),
    )
}

#[test]
fn a_master_page_for_both_pages_shows_on_every_page() {
    let paras = vec![
        with_master_pages(1 << 29, &[&[Para::new().text("back")]]).text("one"),
        Para::new().page_start().text("two"),
    ];
    let text = plain(&paras);
    assert_eq!(
        text.matches("<!-- master page -->\nback\n<!-- /master page -->")
            .count(),
        2,
        "{text}"
    );
    assert!(
        text.starts_with(
            "<!-- page 1 -->\n\n<!-- master page -->\nback\n<!-- /master page -->\n\none"
        ),
        "{text}"
    );
}

#[test]
fn a_numbered_master_page_wins_over_the_last_page_and_the_last_over_parity() {
    let first = with_master_pages(
        (1 << 30) | (1 << 31),
        &[&[Para::new().text("even")], &[Para::new().text("odd")]],
    )
    .text("one")
    .records(crate::fixture::extended_master_page(
        1,
        3,
        &[Para::new().text("last")],
    ))
    .records(crate::fixture::extended_master_page(
        1,
        5,
        &[Para::new().text("second")],
    ));
    let paras = vec![
        first,
        Para::new().page_start().text("two"),
        Para::new().page_start().text("three"),
        Para::new().page_start().text("four"),
    ];
    let text = plain(&paras);
    let pages: Vec<&str> = text.split("<!-- page ").skip(1).collect();
    let shown: Vec<&str> = pages
        .iter()
        .map(|page| {
            page.split("<!-- master page -->\n")
                .nth(1)
                .unwrap()
                .split('\n')
                .next()
                .unwrap()
        })
        .collect();
    assert_eq!(shown, ["odd", "second", "odd", "last"], "{text}");
}

#[test]
fn a_page_hiding_of_the_master_page_leaves_it_out_of_that_page() {
    let hide = Para::new()
        .control(
            16,
            b"pghd",
            crate::fixture::control_header(1, b"pghd", &4u32.to_le_bytes()),
        )
        .text("cover");
    let paras = vec![
        with_master_pages(1 << 29, &[&[Para::new().text("back")]]).text("one"),
        hide.page_start(),
    ];
    let text = plain(&paras);
    let pages: Vec<&str> = text.split("<!-- page ").skip(1).collect();
    assert!(pages[0].contains("back"), "{text}");
    assert!(!pages[1].contains("back"), "{text}");
}

#[test]
fn each_section_shows_its_own_last_and_numbered_master_pages() {
    let section = |last: &str, first: &str| {
        let opening = Para::new()
            .page_start()
            .text("start")
            .records(crate::fixture::extended_master_page(
                1,
                3,
                &[Para::new().text(last)],
            ))
            .records(crate::fixture::extended_master_page(
                1,
                4,
                &[Para::new().text(first)],
            ));
        let paras = [opening, Para::new().page_start().text("end")];
        crate::fixture::paragraphs(0, &paras)
    };
    let bytes = crate::fixture::hwp(
        &Shapes::plain(),
        &[
            section("last one", "first one"),
            section("last two", "first two"),
        ],
    );
    let text = crate::to_markdown(&bytes).unwrap();
    let shown: Vec<&str> = text
        .split("<!-- page ")
        .skip(1)
        .map(|page| {
            page.split("<!-- master page -->\n")
                .nth(1)
                .and_then(|rest| rest.split('\n').next())
                .unwrap_or("")
        })
        .collect();
    assert_eq!(
        shown,
        ["first one", "last one", "first two", "last two"],
        "{text}"
    );
}

#[test]
fn a_list_header_without_a_text_area_is_no_master_page() {
    let mut list = crate::fixture::list_header(1, 1, &{
        let mut tail = vec![0u8; 20];
        tail[10..12].copy_from_slice(&3u16.to_le_bytes());
        tail
    });
    list.extend(crate::fixture::paragraphs(1, &[Para::new().text("stray")]));
    let paras = [Para::new().text("body").records(list)];
    assert_eq!(plain(&paras), "body\n");
}

fn first_words(text: &str) -> Vec<&str> {
    text.split("<!-- page ")
        .skip(1)
        .map(|page| page.lines().nth(2).unwrap_or(""))
        .collect()
}

#[test]
fn a_line_higher_than_the_one_before_starts_a_page_in_one_column() {
    let paras = vec![
        Para::new().lines(&[(0, 0), (1000, 0)]).text("one"),
        Para::new().lines(&[(0, 0)]).text("two"),
        Para::new().lines(&[(1000, 0)]).text("still two"),
    ];
    let text = plain(&paras);
    assert_eq!(first_words(&text), ["one", "two"], "{text}");
}

#[test]
fn a_line_higher_than_the_one_before_starts_the_next_column_before_the_next_page() {
    let columns = Para::new()
        .control(2, b"cold", crate::fixture::column_definition(1, 2))
        .lines(&[(0, 0), (4000, 0)])
        .text("left");
    let paras = vec![
        columns,
        Para::new().lines(&[(0, 0), (4000, 0)]).text("right"),
        Para::new().lines(&[(0, 0)]).text("next page"),
    ];
    let text = plain(&paras);
    assert_eq!(first_words(&text), ["left", "next page"], "{text}");
}

#[test]
fn a_column_definition_below_a_title_starts_its_columns_on_that_page() {
    let paras = vec![
        Para::new().lines(&[(0, 0)]).text("title"),
        Para::new()
            .control(2, b"cold", crate::fixture::column_definition(1, 2))
            .lines(&[(5000, 0), (8000, 0)])
            .text("left"),
        Para::new().lines(&[(5000, 0), (8000, 0)]).text("right"),
        Para::new().lines(&[(0, 0)]).text("next page"),
    ];
    let text = plain(&paras);
    assert_eq!(first_words(&text), ["title", "next page"], "{text}");
}

#[test]
fn a_page_that_starts_inside_a_paragraph_is_marked_after_it() {
    let paras = vec![
        Para::new().lines(&[(60000, 0), (0, 0)]).text("across"),
        Para::new().lines(&[(1000, 0)]).text("after"),
    ];
    let text = plain(&paras);
    assert_eq!(first_words(&text), ["across", "after"], "{text}");
}

#[test]
fn a_flagged_column_start_moves_to_the_next_column() {
    let paras = vec![
        Para::new()
            .control(2, b"cold", crate::fixture::column_definition(1, 2))
            .lines(&[(0, 0)])
            .text("left"),
        Para::new().lines(&[(0, 2), (4000, 0)]).text("right"),
        Para::new().lines(&[(0, 0)]).text("next page"),
    ];
    let text = plain(&paras);
    assert_eq!(first_words(&text), ["left", "next page"], "{text}");
}

#[test]
fn pages_that_pass_inside_one_paragraph_still_count() {
    let long = Para::new()
        .lines(&[(0, 0), (60000, 0), (0, 0), (60000, 0), (0, 0)])
        .text("long")
        .records(crate::fixture::extended_master_page(
            1,
            6,
            &[Para::new().text("third")],
        ));
    let paras = vec![long, Para::new().lines(&[(1000, 0)]).text("after")];
    let text = plain(&paras);
    assert!(text.starts_with("<!-- page 1 -->\n\nlong\n"), "{text}");
    assert!(
        text.contains(
            "<!-- page 3 -->\n\n<!-- master page -->\nthird\n<!-- /master page -->\n\nafter"
        ),
        "{text}"
    );
    assert!(!text.contains("<!-- page 2 -->"), "{text}");
}

#[test]
fn a_note_reference_carries_the_marks_its_section_prints_around_the_number() {
    let section = Para::new().control(
        2,
        b"secd",
        crate::fixture::section_with_note_marks(1, [('\0', ')'), ('\u{BB38}', '\u{FF09}')]),
    );
    let body = Para::new()
        .text("a")
        .control(17, b"fn  ", note(1, b"fn  ", &[Para::new().text("foot")]))
        .text(" b")
        .control(17, b"en  ", note(1, b"en  ", &[Para::new().text("end")]));
    assert_eq!(
        plain(&[section, body]),
        "a[^1]) b\u{BB38}[^2]\u{FF09}\n\n[^1]: foot\n[^2]: end\n"
    );
}

#[test]
fn a_note_without_marks_is_a_bare_reference() {
    let body =
        Para::new()
            .text("a")
            .control(17, b"fn  ", note(1, b"fn  ", &[Para::new().text("foot")]));
    assert_eq!(plain(&[body]), "a[^1]\n\n[^1]: foot\n");
}

use super::*;
use crate::hwpx::fixture::cell;
use crate::hwpx::fixture::header;
use crate::hwpx::fixture::hwpx as build;
use crate::hwpx::fixture::markdown;
use crate::hwpx::fixture::one;
use crate::hwpx::fixture::p;
use crate::hwpx::fixture::package;
use crate::hwpx::fixture::pid;
use crate::hwpx::fixture::pp;
use crate::hwpx::fixture::run;
use crate::hwpx::fixture::section;
use crate::hwpx::fixture::section_with;
use crate::hwpx::fixture::sub_list;
use crate::hwpx::fixture::t;
use crate::hwpx::fixture::table;
use crate::hwpx::fixture::text;
use crate::hwpx::fixture::zip;
use crate::source::Control;
use crate::source::Frame;
use crate::source::Inline;

fn read_document(bytes: &[u8]) -> Document {
    read(bytes, &Limits::default(), &mut Budget::unlimited()).unwrap()
}

fn kind(bytes: &[u8]) -> ErrorKind {
    crate::to_markdown(bytes).unwrap_err().kind()
}

#[test]
fn a_paragraph_is_its_text() {
    assert_eq!(markdown(&text("hello")), "hello\n");
    assert_eq!(markdown(&(text("a") + &text("b"))), "a\n\nb\n");
}

#[test]
fn sections_come_in_the_order_of_the_spine() {
    let bytes = build(&[section(&text("first")), section(&text("second"))]);
    let document = read_document(&bytes);
    assert_eq!(document.sections.len(), 2);
    let hpf = crate::hwpx::fixture::content_hpf(2, "").replace(
        "<opf:itemref idref=\"section0\"/><opf:itemref idref=\"section1\"/>",
        "<opf:itemref idref=\"section1\"/><opf:itemref idref=\"section0\"/>",
    );
    let (one, two) = (section(&text("first")), section(&text("second")));
    let bytes = zip(
        &[
            (
                "META-INF/container.xml",
                crate::hwpx::fixture::CONTAINER.as_bytes(),
            ),
            ("Contents/content.hpf", hpf.as_bytes()),
            ("Contents/header.xml", header().as_bytes()),
            ("Contents/section0.xml", one.as_bytes()),
            ("Contents/section1.xml", two.as_bytes()),
        ],
        false,
    );
    assert_eq!(
        crate::to_markdown(&bytes).unwrap(),
        "<!-- page 1 -->\n\nsecond\n\n<!-- page 2 -->\n\nfirst\n"
    );
}

#[test]
fn a_section_named_twice_in_another_case_is_read_once() {
    let hpf = crate::hwpx::fixture::content_hpf(
        1,
        "<opf:item id=\"again\" href=\"contents/SECTION0.xml\" media-type=\"application/xml\"/>",
    )
    .replace(
        "<opf:itemref idref=\"section0\"/>",
        "<opf:itemref idref=\"section0\"/><opf:itemref idref=\"again\"/>",
    );
    let body = section(&text("once"));
    let bytes = zip(
        &[
            (
                "META-INF/container.xml",
                crate::hwpx::fixture::CONTAINER.as_bytes(),
            ),
            ("Contents/content.hpf", hpf.as_bytes()),
            ("Contents/header.xml", header().as_bytes()),
            ("Contents/section0.xml", body.as_bytes()),
        ],
        false,
    );
    assert_eq!(crate::to_markdown(&bytes).unwrap(), "once\n");
}

#[test]
fn a_package_without_a_manifest_reads_the_default_parts() {
    let body = section(&text("plain"));
    let head = header();
    let bytes = zip(
        &[
            ("Contents/header.xml", head.as_bytes()),
            ("Contents/section0.xml", body.as_bytes()),
        ],
        false,
    );
    assert_eq!(crate::to_markdown(&bytes).unwrap(), "plain\n");
}

#[test]
fn a_zip_that_is_not_hwpx_is_not_hwp() {
    assert_eq!(
        kind(&zip(&[("word/document.xml", b"<w/>")], false)),
        ErrorKind::NotHwp
    );
    let head = header();
    let bytes = zip(&[("Contents/header.xml", head.as_bytes())], false);
    assert_eq!(kind(&bytes), ErrorKind::NotHwp);
}

#[test]
fn an_encrypted_package_is_unsupported() {
    let manifest = b"<manifest><manifest:encryption-data/></manifest>";
    let bytes = package(
        &header(),
        &[section(&text("x"))],
        "",
        &[("META-INF/manifest.xml", manifest)],
    );
    assert_eq!(kind(&bytes), ErrorKind::Unsupported);
}

#[test]
fn emphasis_comes_from_the_character_shape() {
    let body = p(&[
        run(1, &t("b")),
        run(2, &t("i")),
        run(3, &t("u")),
        run(4, &t("s")),
        run(5, &t("p")),
        run(6, &t("q")),
    ]
    .concat());
    let md = markdown(&body);
    assert_eq!(
        md,
        "<strong>b</strong>*i*<u>u</u>~~s~~<sup>p</sup><sub>q</sub>\n"
    );
}

#[test]
fn a_shape_that_marks_both_script_positions_is_a_superscript() {
    let head = header().replace(
        "<hh:charPr id=\"6\"><hh:fontRef hangul=\"0\"/><hh:subscript/>",
        "<hh:charPr id=\"6\"><hh:fontRef hangul=\"0\"/><hh:supscript/><hh:subscript/>",
    );
    let bytes = package(&head, &[section(&p(&run(6, &t("x"))))], "", &[]);
    let document = read_document(&bytes);
    assert_eq!(
        document.char_shapes[6].vertical,
        crate::source::Baseline::Superscript
    );
}

#[test]
fn a_strikethrough_with_a_three_d_shape_is_no_line() {
    let head = header().replace(
        "<hh:strikeout shape=\"SOLID\"/>",
        "<hh:strikeout shape=\"3D\"/>",
    );
    let document = read_document(&package(&head, &[section(&text("x"))], "", &[]));
    assert!(!document.char_shapes[4].strike);
    let document = read_document(&one(&text("x")));
    assert!(document.char_shapes[4].strike);
}

#[test]
fn the_header_gives_the_hangul_font_and_underline_below_only() {
    let head = header().replace(
        "<hh:charPr id=\"2\"><hh:fontRef hangul=\"0\"/>",
        "<hh:charPr id=\"2\"><hh:fontRef hangul=\"0\"/><hh:underline type=\"TOP\"/>",
    );
    let document = read_document(&package(&head, &[section(&text("x"))], "", &[]));
    let face = document.char_shapes[0].face.unwrap();
    assert_eq!(document.faces[face], "Batang");
    assert!(document.char_shapes[3].underline);
    assert!(!document.char_shapes[2].underline);
}

#[test]
fn line_breaks_tabs_and_special_spaces_are_text_pieces() {
    let body =
        text("a<hp:lineBreak/>b<hp:tab/>c<hp:nbSpace/>d<hp:fwSpace/>e<hp:hyphen/>f<hp:hypen/>g");
    assert_eq!(markdown(&body), "a\\\nb\tc d e-f-g\n");
}

#[test]
fn text_pieces_of_the_same_shape_join_across_runs() {
    let body = p(&(run(0, &t("ab")) + &run(0, &t("cd")) + &run(1, &t("ef"))));
    let document = read_document(&one(&body));
    let content = &document.sections[0].paragraphs[0].content;
    assert_eq!(content.len(), 2);
    assert_eq!(markdown(&body), "abcd**ef**\n");
}

#[test]
fn an_outline_paragraph_is_a_heading_with_the_label_of_the_outline_numbering() {
    let first = section_with("", "<hp:secPr outlineShapeIDRef=\"1\"/>");
    let body = first.replace(
        "</hs:sec>",
        &(pp(1, &run(0, &t("Top"))) + &pp(2, &run(0, &t("Sub"))) + "</hs:sec>"),
    );
    let md = crate::to_markdown(&build(&[body])).unwrap();
    assert_eq!(md, "# 1. Top\n\n## \u{AC00}. Sub\n");
}

#[test]
fn a_style_named_for_an_outline_level_is_a_heading_without_a_label() {
    let body = format!(
        "<hp:p paraPrIDRef=\"0\" styleIDRef=\"1\">{}</hp:p>",
        run(0, &t("Styled"))
    );
    assert_eq!(markdown(&body), "### Styled\n");
}

#[test]
fn numbered_and_bulleted_paragraphs_are_list_items() {
    let body = pp(3, &run(0, &t("one"))) + &pp(3, &run(0, &t("two"))) + &pp(4, &run(0, &t("dot")));
    let md = markdown(&body);
    assert!(md.contains("1. one"), "{md}");
    assert!(md.contains("2. two"), "{md}");
    assert!(md.contains("- dot"), "{md}");
}

#[test]
fn a_paragraph_that_names_no_numbering_is_body_text() {
    let head = header().replace(
        "idRef=\"1\" level=\"0\"/></hh:paraPr><hh:paraPr id=\"4\"",
        "idRef=\"9\" level=\"0\"/></hh:paraPr><hh:paraPr id=\"4\"",
    );
    let bytes = package(&head, &[section(&pp(3, &run(0, &t("loose"))))], "", &[]);
    assert_eq!(crate::to_markdown(&bytes).unwrap(), "loose\n");
}

#[test]
fn the_branch_of_a_switch_that_names_a_known_namespace_is_taken() {
    let document = read_document(&one(&text("x")));
    assert_eq!(
        document.para_shapes[7].heading,
        crate::source::Heading::Outline { level: 8 }
    );
    let head = header().replace("2016/paragraph", "2099/unknown");
    let document = read_document(&package(&head, &[section(&text("x"))], "", &[]));
    assert_eq!(
        document.para_shapes[7].heading,
        crate::source::Heading::None
    );
}

#[test]
fn a_switch_inside_a_run_gives_its_default_branch() {
    let body = p(&run(
        0,
        "<hp:switch><hp:case hp:required-namespace=\"urn:unknown\"><hp:t>case</hp:t></hp:case><hp:default><hp:t>default</hp:t></hp:default></hp:switch>",
    ));
    assert_eq!(markdown(&body), "default\n");
}

#[test]
fn a_hyperlink_field_makes_a_link_to_the_target_of_its_command() {
    let begin = "<hp:ctrl><hp:fieldBegin type=\"HYPERLINK\"><hp:parameters><hp:stringParam name=\"Command\">https\\://example.com/a\\;b;1;0;</hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl>";
    let body = p(&(run(0, &(begin.to_string() + &t("click")))
        + &run(0, "<hp:ctrl><hp:fieldEnd/></hp:ctrl>")
        + &run(0, &t(" after"))));
    assert_eq!(markdown(&body), "[click](https://example.com/a;b) after\n");
}

#[test]
fn a_click_here_field_that_is_not_dirty_leaves_out_its_guide() {
    let field = |dirty: &str, text: &str| {
        let begin = format!(
            "<hp:ctrl><hp:fieldBegin type=\"CLICK_HERE\"{dirty}><hp:parameters><hp:stringParam name=\"Command\">Clickhere:set:1:Direction:wstring:4:Note HelpState:wstring:0:</hp:stringParam><hp:stringParam name=\"Direction\">Type here</hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl>"
        );
        p(&(run(0, &(t("To: ") + &begin + &t(text)))
            + &run(0, "<hp:ctrl><hp:fieldEnd/></hp:ctrl>")))
    };
    assert_eq!(markdown(&field(" dirty=\"0\"", "Type here")), "To:\n");
    assert_eq!(markdown(&field("", "Type here")), "To:\n");
    assert_eq!(
        markdown(&field(" dirty=\"1\"", "Type here")),
        "To: Type here\n"
    );
    assert_eq!(markdown(&field(" dirty=\"0\"", "Lee")), "To: Lee\n");
}

#[test]
fn text_art_is_the_text_it_draws_one_line_per_line() {
    let art = "<hp:textart id=\"1\" text=\"Big \u{240D}\u{240A}title\"><hp:shapeComment>art</hp:shapeComment></hp:textart>";
    assert_eq!(
        markdown(&p(&run(0, &(t("a") + art)))),
        "a\n\nBig\\\ntitle\n"
    );
    let empty = "<hp:textart id=\"1\" text=\" \"/>";
    assert_eq!(markdown(&p(&run(0, &(t("a") + empty)))), "a\n");
}

#[test]
fn a_bookmark_is_an_anchor_only_when_a_link_targets_it() {
    let mark = "<hp:ctrl><hp:bookmark name=\"spot\"/></hp:ctrl>";
    let alone = markdown(&p(&run(0, &(mark.to_string() + &t("x")))));
    assert_eq!(alone, "x\n");
    let link = "<hp:ctrl><hp:fieldBegin type=\"HYPERLINK\"><hp:parameters><hp:stringParam name=\"Command\">#spot;1;0;</hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl>";
    let body = p(&run(0, &(mark.to_string() + &t("x"))))
        + &p(&run(
            0,
            &(link.to_string() + &t("go") + "<hp:ctrl><hp:fieldEnd/></hp:ctrl>"),
        ));
    let md = markdown(&body);
    assert!(
        md.contains("<a id=\"spot\"></a>") || md.contains("(#spot)"),
        "{md}"
    );
}

#[test]
fn a_cross_reference_goes_to_a_bookmark_field() {
    let mark = "<hp:ctrl><hp:fieldBegin type=\"BOOKMARK\" name=\"spot\"/></hp:ctrl><hp:t>x</hp:t><hp:ctrl><hp:fieldEnd/></hp:ctrl>";
    let reference = "<hp:ctrl><hp:fieldBegin type=\"CROSSREF\"><hp:parameters><hp:stringParam name=\"Command\">?spot;6;0;0;0;</hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl><hp:t>1</hp:t><hp:ctrl><hp:fieldEnd/></hp:ctrl>";
    let body = p(&run(0, reference)) + &p(&run(0, mark));
    assert_eq!(markdown(&body), "[1](#spot)\n\n<a id=\"spot\"></a>x\n");
}

#[test]
fn a_footnote_is_a_note_reference_and_a_note() {
    let note = format!(
        "<hp:ctrl><hp:footNote>{}</hp:footNote></hp:ctrl>",
        sub_list(&p(&run(
            0,
            "<hp:ctrl><hp:autoNum num=\"1\" numType=\"FOOTNOTE\"/></hp:ctrl><hp:t> the note</hp:t>"
        )))
    );
    let md = markdown(&p(&run(0, &(t("body") + &note))));
    assert_eq!(md, "body[^1]\n\n[^1]: the note\n");
}

#[test]
fn a_hidden_comment_is_a_comment_where_it_sits() {
    let ctrl = format!(
        "<hp:ctrl><hp:hiddenComment>{}</hp:hiddenComment></hp:ctrl>",
        sub_list(&text("inside"))
    );
    assert_eq!(
        markdown(&p(&run(0, &(t("body") + &ctrl + &t(" more"))))),
        "body[^c1] more\n\n[^c1]: inside\n"
    );
    let empty = format!(
        "<hp:ctrl><hp:hiddenComment>{}</hp:hiddenComment></hp:ctrl>",
        sub_list(&text(""))
    );
    assert_eq!(markdown(&p(&run(0, &(t("body") + &empty)))), "body\n");
}

#[test]
fn a_memo_is_a_comment_after_the_text_it_marks_with_its_author() {
    let begin = format!(
        "<hp:ctrl><hp:fieldBegin id=\"5\" type=\"MEMO\"><hp:parameters><hp:stringParam name=\"Command\">MEMO/65535/1/1/1/kim/\\;;</hp:stringParam><hp:stringParam name=\"Author\">Kim</hp:stringParam></hp:parameters>{}</hp:fieldBegin></hp:ctrl>",
        sub_list(&text("check this"))
    );
    let body = t("see ")
        + &begin
        + &t("here")
        + "<hp:ctrl><hp:fieldEnd beginIDRef=\"5\"/></hp:ctrl>"
        + &t(" now");
    assert_eq!(
        markdown(&p(&run(0, &body))),
        "see here[^c1] now\n\n[^c1]: **Kim** check this\n"
    );
}

#[test]
fn memo_fields_of_one_number_share_one_comment() {
    let begin = |id: u32| {
        format!(
            "<hp:ctrl><hp:fieldBegin id=\"{id}\" type=\"MEMO\"><hp:parameters><hp:stringParam name=\"Command\">MEMO/65535/1/1/1/kim/\\;;</hp:stringParam></hp:parameters>{}</hp:fieldBegin></hp:ctrl>",
            sub_list(&text("check this"))
        )
    };
    let end = |id: u32| format!("<hp:ctrl><hp:fieldEnd beginIDRef=\"{id}\"/></hp:ctrl>");
    let body = begin(5) + &t("one") + &end(5) + &t(" ") + &begin(6) + &t("two") + &end(6);
    assert_eq!(
        markdown(&p(&run(0, &body))),
        "one[^c1] two[^c1]\n\n[^c1]: **kim** check this\n"
    );
}

fn running(tag: &str, apply: &str, words: &str) -> String {
    format!(
        "<hp:ctrl><hp:{tag} applyPageType=\"{apply}\">{}</hp:{tag}></hp:ctrl>",
        sub_list(&text(words))
    )
}

#[test]
fn a_header_and_a_footer_show_around_the_page() {
    let body = p(&run(
        0,
        &(running("header", "BOTH", "top") + &running("footer", "BOTH", "bottom") + &t("body")),
    ));
    assert_eq!(
        markdown(&body),
        "<!-- header -->\ntop\n<!-- /header -->\n\nbody\n\n<!-- footer -->\nbottom\n<!-- /footer -->\n"
    );
}

#[test]
fn a_noncharacter_in_body_or_footer_text_is_dropped_and_the_page_number_stays() {
    let number = "<hp:ctrl><hp:autoNum num=\"1\" numType=\"PAGE\"/></hp:ctrl>";
    let footer = format!(
        "<hp:ctrl><hp:footer applyPageType=\"BOTH\">{}</hp:footer></hp:ctrl>",
        sub_list(&p(&run(0, &(t("a\u{FDD0}b\u{FFFF}\u{1FFFE}c ") + number))))
    );
    let body = p(&run(0, &(footer + &t("t\u{FDEF}wo"))));
    assert_eq!(
        markdown(&body),
        "two\n\n<!-- footer -->\nabc 1\n<!-- /footer -->\n"
    );
}

#[test]
fn headers_apply_by_the_parity_of_the_page() {
    let body = p(&run(
        0,
        &(running("header", "ODD", "odd head")
            + &running("header", "EVEN", "even head")
            + &t("one")),
    )) + &section_break_page("two")
        + &section_break_page("three");
    let md = markdown(&body);
    let pages: Vec<&str> = md.split("<!-- page ").skip(1).collect();
    assert!(pages[0].contains("odd head"), "{md}");
    assert!(pages[1].contains("even head"), "{md}");
    assert!(pages[2].contains("odd head"), "{md}");
}

#[test]
fn a_page_hiding_leaves_the_header_out_of_its_page() {
    let hide = "<hp:ctrl><hp:pageHiding hideHeader=\"1\" hideFooter=\"0\"/></hp:ctrl>";
    let body = p(&run(0, &(running("header", "BOTH", "head") + &t("one"))))
        + &section_break_page("two")
        + &format!(
            "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\" pageBreak=\"1\">{}</hp:p>",
            run(0, &(hide.to_string() + &t("three")))
        );
    let md = markdown(&body);
    let pages: Vec<&str> = md.split("<!-- page ").skip(1).collect();
    assert!(pages[1].contains("head"), "{md}");
    assert!(!pages[2].contains("head"), "{md}");
}

#[test]
fn a_table_has_cells_by_address_and_spans() {
    let rows = vec![
        vec![cell(0, 0, 2, 1, "head"), cell(2, 0, 1, 1, "x")],
        vec![
            cell(0, 1, 1, 1, "a"),
            cell(1, 1, 1, 1, "b"),
            cell(2, 1, 1, 1, "c"),
        ],
    ];
    let md = markdown(&p(&run(0, &table(&rows))));
    assert!(md.starts_with("| head |  | x |"), "{md}");
    assert!(md.contains("| a | b | c |"), "{md}");
    let document = read_document(&one(&p(&run(0, &table(&rows)))));
    let crate::source::Inline::Control(control) = &document.sections[0].paragraphs[0].content[0]
    else {
        panic!("no control");
    };
    let crate::source::Control::Table(table) = &**control else {
        panic!("no table");
    };
    assert_eq!((table.rows, table.cols, table.cells.len()), (2, 1, 5));
    assert_eq!(table.cells[0].col_span, 2);
}

#[test]
fn a_header_cell_keeps_a_table_of_one_column_a_table() {
    let rows = |head: &str| {
        vec![
            vec![cell(0, 0, 1, 1, "name").replace("<hp:tc>", head)],
            vec![cell(0, 1, 1, 1, "Kim")],
        ]
    };
    let headed = markdown(&p(&run(0, &table(&rows("<hp:tc header=\"1\">")))));
    assert_eq!(headed, "| name |\n| --- |\n| Kim |\n");
    let plain = markdown(&p(&run(0, &table(&rows("<hp:tc>")))));
    assert_eq!(plain, "name\n\nKim\n");
}

#[test]
fn a_box_set_as_a_character_in_a_line_of_text_is_written_in_that_line() {
    let boxed = table(&[vec![cell(0, 0, 1, 1, "box")]]);
    let in_line = boxed.replace("<hp:tr>", "<hp:pos treatAsChar=\"1\"/><hp:tr>");
    let body =
        p(&run(0, &(t("a ") + &in_line + &t(" b")))) + &p(&run(0, &(t("c ") + &boxed + &t(" d"))));
    assert_eq!(markdown(&body), "a box b\n\nc  d\n\nbox\n");
}

#[test]
fn a_caption_goes_by_its_side() {
    let caption = |side: &str| {
        format!(
            "<hp:caption side=\"{side}\">{}</hp:caption>",
            sub_list(&text("cap"))
        )
    };
    let inner = table(&[vec![cell(0, 0, 1, 1, "c")]]);
    let top = markdown(&p(&run(
        0,
        &inner.replace("<hp:tr>", &(caption("TOP") + "<hp:tr>")),
    )));
    assert!(top.starts_with("cap\n"), "{top}");
    let bottom = markdown(&p(&run(
        0,
        &inner.replace("<hp:tr>", &(caption("BOTTOM") + "<hp:tr>")),
    )));
    assert!(bottom.trim_end().ends_with("cap"), "{bottom}");
}

#[test]
fn a_picture_names_its_package_item_and_describes_itself() {
    let pic = "<hp:pic><hc:img binaryItemIDRef=\"image1\"/><hp:shapeComment>a  red\ncat</hp:shapeComment></hp:pic>";
    let items = "<opf:item id=\"image1\" href=\"BinData/image1.png\" media-type=\"image/png\" isEmbeded=\"1\"/>";
    let bytes = package(&header(), &[section(&p(&run(0, pic)))], items, &[]);
    assert_eq!(
        crate::to_markdown(&bytes).unwrap(),
        "![a red cat](BinData/image1.png)\n"
    );
}

#[test]
fn a_picture_that_names_no_item_is_left_out_unless_it_has_a_description() {
    let pic = "<hp:pic><hc:img binaryItemIDRef=\"nothing\"/></hp:pic>";
    let empty = "<hp:pic><hc:img binaryItemIDRef=\"\"/></hp:pic>";
    let described =
        "<hp:pic><hp:shapeComment>logo</hp:shapeComment><hc:img binaryItemIDRef=\"\"/></hp:pic>";
    assert_eq!(markdown(&p(&run(0, pic))), "");
    assert_eq!(markdown(&p(&run(0, empty))), "");
    assert_eq!(markdown(&p(&run(0, described))), "![logo]()\n");
}

#[test]
fn a_linked_item_is_a_link_and_an_embedded_one_is_data() {
    let items = "<opf:item id=\"a\" href=\"BinData/a.png\" isEmbeded=\"0\"/><opf:item id=\"b\" href=\"BinData/b.png\" isEmbeded=\"1\"/><opf:item id=\"c\" href=\"Other/c.png\"/>";
    let bytes = package(&header(), &[section(&text("x"))], items, &[]);
    let document = read_document(&bytes);
    assert_eq!(
        document.bin_items,
        [
            crate::source::BinItem::Link {
                path: "BinData/a.png".into()
            },
            crate::source::BinItem::Embedded {
                path: "BinData/b.png".into()
            },
        ]
    );
}

#[test]
fn a_group_gives_its_pictures_and_the_text_of_its_shapes() {
    let items = "<opf:item id=\"i\" href=\"BinData/i.png\" isEmbeded=\"1\"/>";
    let group = format!(
        "<hp:container><hp:pic><hc:img binaryItemIDRef=\"i\"/></hp:pic><hp:rect><hp:drawText>{}</hp:drawText></hp:rect></hp:container>",
        sub_list(&text("boxed"))
    );
    let bytes = package(&header(), &[section(&p(&run(0, &group)))], items, &[]);
    assert_eq!(
        crate::to_markdown(&bytes).unwrap(),
        "![](BinData/i.png)\n\nboxed\n"
    );
}

#[test]
fn the_text_of_a_text_box_follows_the_paragraph_that_holds_it() {
    let rect = format!(
        "<hp:rect><hp:drawText>{}</hp:drawText></hp:rect>",
        sub_list(&text("inside"))
    );
    assert_eq!(
        markdown(&p(&run(0, &(t("before") + &rect)))),
        "before\n\ninside\n"
    );
}

#[test]
fn a_text_box_treated_as_a_character_between_text_is_written_in_its_line() {
    let rect = format!(
        "<hp:rect><hp:pos treatAsChar=\"1\"/><hp:drawText>{}</hp:drawText></hp:rect>",
        sub_list(&text("word"))
    );
    assert_eq!(
        markdown(&p(&run(0, &(t("all ") + &rect + &t(" here"))))),
        "all word here\n"
    );
}

#[test]
fn an_equation_is_its_script_with_its_description_kept_apart() {
    let eq = "<hp:equation><hp:shapeComment>desc</hp:shapeComment><hp:script>a over b</hp:script></hp:equation>";
    let document = read_document(&one(&p(&run(0, eq))));
    let crate::source::Inline::Control(control) = &document.sections[0].paragraphs[0].content[0]
    else {
        panic!("no control");
    };
    let crate::source::Control::Equation {
        script,
        description,
        ..
    } = &**control
    else {
        panic!("no equation");
    };
    assert_eq!(
        (script.as_str(), description.as_str()),
        ("a over b", "desc")
    );
}

#[test]
fn automatic_numbers_of_figures_and_tables_are_written_and_pages_are_not() {
    let body = p(&run(
        0,
        "<hp:ctrl><hp:autoNum num=\"3\" numType=\"PICTURE\"/></hp:ctrl><hp:ctrl><hp:autoNum num=\"9\" numType=\"PAGE\"/></hp:ctrl><hp:t>x</hp:t>",
    ));
    assert_eq!(markdown(&body), "3x\n");
}

#[test]
fn an_automatic_number_takes_the_emphasis_of_its_run() {
    let body = p(&run(
        1,
        "<hp:t>Table </hp:t><hp:ctrl><hp:autoNum num=\"7\" numType=\"TABLE\"/></hp:ctrl><hp:t> title</hp:t>",
    ));
    assert_eq!(markdown(&body), "**Table 7 title**\n");
}

#[test]
fn a_page_marker_is_written_for_each_way_a_paragraph_can_start_a_page() {
    let flagged = "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\"><hp:run charPrIDRef=\"0\"><hp:t>b</hp:t></hp:run><hp:linesegarray><hp:lineseg flags=\"393217\"/></hp:linesegarray></hp:p>";
    let unflagged = "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\"><hp:run charPrIDRef=\"0\"><hp:t>b</hp:t></hp:run><hp:linesegarray><hp:lineseg flags=\"393216\"/></hp:linesegarray></hp:p>";
    let broken = "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\" pageBreak=\"1\"><hp:run charPrIDRef=\"0\"><hp:t>b</hp:t></hp:run></hp:p>";
    for (second, pages) in [(flagged, true), (unflagged, false), (broken, true)] {
        let md = markdown(&(text("a") + second));
        assert_eq!(md.contains("<!-- page 2 -->"), pages, "{md}");
    }
    let md = markdown(&(text("a") + &pp(5, &run(0, &t("b")))));
    assert!(md.contains("<!-- page 2 -->"), "{md}");
}

#[test]
fn another_year_and_prefix_of_the_same_namespaces_read_the_same() {
    let swap = |text: String| {
        text.replace("hancom.co.kr/hwpml/2011/", "hancom.co.kr/hwpml/2016/")
            .replace("hp:", "q:")
            .replace("xmlns:hp=", "xmlns:q=")
    };
    let body = swap(section(&text("same")));
    let head = swap(header());
    let bytes = package(&head, &[body], "", &[]);
    assert_eq!(crate::to_markdown(&bytes).unwrap(), "same\n");
}

#[test]
fn a_section_broken_after_it_began_keeps_the_text_before_the_break() {
    let broken = section(&(text("kept") + "<hp:p><hp:run><hp:t>lost")).replace("</hs:sec>", "");
    let bytes = package(&header(), &[broken], "", &[]);
    let md = crate::to_markdown(&bytes).unwrap();
    assert!(md.starts_with("kept"), "{md}");
}

#[test]
fn a_part_that_is_no_xml_is_damaged() {
    let bytes = package(&header(), &["not xml at all".to_string()], "", &[]);
    assert_eq!(kind(&bytes), ErrorKind::Damaged);
}

#[test]
fn a_named_section_that_is_missing_from_the_archive_is_skipped() {
    let hpf = crate::hwpx::fixture::content_hpf(2, "");
    let body = section(&text("only"));
    let head = header();
    let bytes = zip(
        &[
            ("Contents/content.hpf", hpf.as_bytes()),
            ("Contents/header.xml", head.as_bytes()),
            ("Contents/section0.xml", body.as_bytes()),
        ],
        false,
    );
    assert_eq!(crate::to_markdown(&bytes).unwrap(), "only\n");
}

#[test]
fn the_section_outline_numbering_and_start_page_come_from_the_section_properties() {
    let first = "<hp:secPr outlineShapeIDRef=\"1\"><hp:startNum page=\"5\"/></hp:secPr>";
    let document = read_document(&build(&[section_with(&text("x"), first)]));
    assert_eq!(document.sections[0].outline_numbering, Some(0));
    assert_eq!(document.sections[0].page_start, Some(5));
}

#[test]
fn a_nested_control_past_the_depth_limit_is_dropped() {
    let mut body = text("deep");
    for _ in 0..10 {
        body = p(&run(
            0,
            &table(&[vec![format!("<hp:tc>{}</hp:tc>", sub_list(&body))]]),
        ));
    }
    let limits = Limits {
        max_depth: 3,
        ..Limits::default()
    };
    let bytes = one(&body);
    let md = crate::to_markdown_with(&bytes, &crate::Options::default().limits(limits)).unwrap();
    assert!(!md.contains("deep"));
    assert!(crate::to_markdown(&bytes).unwrap().contains("deep"));
}

#[test]
fn a_dutmal_is_ruby_text_with_its_main_and_sub_text() {
    let dutmal = "<hp:dutmal posType=\"TOP\"><hp:mainText>\u{6F22}\u{5B57}</hp:mainText><hp:subText>kanji</hp:subText></hp:dutmal>";
    let body = p(&run(0, &(t("a ") + dutmal + &t(" b"))));
    assert_eq!(
        markdown(&body),
        "a <ruby>\u{6F22}\u{5B57}<rt>kanji</rt></ruby> b\n"
    );
    let document = read_document(&one(&body));
    let Inline::Control(control) = &document.sections[0].paragraphs[0].content[1] else {
        panic!("no control");
    };
    assert_eq!(
        **control,
        Control::Ruby {
            base: "\u{6F22}\u{5B57}".to_string(),
            reading: "kanji".to_string(),
        }
    );
}

#[test]
fn a_dutmal_with_one_side_is_plain_text() {
    let only_main = "<hp:dutmal><hp:mainText>base</hp:mainText></hp:dutmal>";
    let only_sub = "<hp:dutmal><hp:subText>guide</hp:subText></hp:dutmal>";
    let body = p(&run(0, only_main)) + &p(&run(0, only_sub));
    assert_eq!(markdown(&body), "base\n\nguide\n");
}

#[test]
fn a_compose_is_its_characters_in_plain_text() {
    let compose = "<hp:compose circleType=\"CHAR\" composeType=\"OVERLAP\" charPrCnt=\"1\" composeText=\"AB\"><hp:charPr prIDRef=\"0\"/></hp:compose>";
    let body = p(&run(0, &(t("x ") + compose + &t(" y"))));
    assert_eq!(markdown(&body), "x AB y\n");
    let document = read_document(&one(&body));
    let Inline::Control(control) = &document.sections[0].paragraphs[0].content[1] else {
        panic!("no control");
    };
    assert_eq!(
        **control,
        Control::Overlap {
            text: "AB".to_string(),
            frame: Frame::None
        }
    );
}

#[test]
fn a_compose_in_a_shape_is_written_in_that_shape() {
    let compose = |shape: &str, text: &str| {
        format!(
            "<hp:compose circleType=\"{shape}\" composeType=\"SPREAD\" composeText=\"{text}\"/>"
        )
    };
    let body = p(&run(
        0,
        &(compose("SHAPE_CIRCLE", "12")
            + &compose("SHAPE_REVERSAL_CIRCLE", "3")
            + &compose("SHAPE_RECTANGLE", "4")
            + &compose("SHAPE_TRIANGLE", "5")),
    ));
    assert_eq!(markdown(&body), "\u{246B}\u{2778}4\u{20DE}5\n");
}

#[test]
fn a_dutmal_inside_a_control_wrapper_is_read_too() {
    let body = p(&run(
        0,
        "<hp:ctrl><hp:dutmal><hp:mainText>a</hp:mainText><hp:subText>b</hp:subText></hp:dutmal></hp:ctrl>",
    ));
    assert_eq!(markdown(&body), "<ruby>a<rt>b</rt></ruby>\n");
}

fn section_break_page(words: &str) -> String {
    format!(
        "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\" pageBreak=\"1\">{}</hp:p>",
        run(0, &t(words))
    )
}

#[test]
fn a_cross_reference_links_to_the_paragraph_with_the_id_in_its_command() {
    let begin = "<hp:ctrl><hp:fieldBegin type=\"CROSSREF\"><hp:parameters><hp:stringParam name=\"Command\">?#31;0;1;1;0;</hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl>";
    let body = p(&run(
        0,
        &(begin.to_string() + &t("see") + "<hp:ctrl><hp:fieldEnd/></hp:ctrl>"),
    )) + &pid(31, &run(0, &t("target")));
    assert_eq!(
        markdown(&body),
        "[see](#para-31)\n\n<a id=\"para-31\"></a>target\n"
    );
}

#[test]
fn a_cross_reference_to_a_paragraph_that_is_not_there_keeps_only_its_text() {
    let begin = "<hp:ctrl><hp:fieldBegin type=\"CROSSREF\"><hp:parameters><hp:stringParam name=\"Command\">?#31;0;1;1;0;</hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl>";
    let body = p(&run(
        0,
        &(begin.to_string() + &t("see") + "<hp:ctrl><hp:fieldEnd/></hp:ctrl>"),
    )) + &pid(32, &run(0, &t("target")));
    assert_eq!(markdown(&body), "see\n\ntarget\n");
}

#[test]
fn form_controls_show_their_caption_state_and_text() {
    let body = p(&run(
        0,
        concat!(
            "<hp:checkBtn caption=\"yes\" value=\"CHECKED\"/>",
            "<hp:t> and </hp:t>",
            "<hp:radioBtn caption=\"no\" value=\"UNCHECKED\"/>",
            "<hp:t>|</hp:t>",
            "<hp:edit><hp:text>total</hp:text></hp:edit>",
            "<hp:t>|</hp:t>",
            "<hp:comboBox selectedValue=\"red\"/>",
            "<hp:t>|</hp:t>",
            "<hp:btn caption=\"go\" value=\"UNCHECKED\"/>",
        ),
    ));
    assert_eq!(
        markdown(&body),
        "\u{2612} yes and \u{2610} no|total|red|go\n"
    );
}

#[test]
fn a_wingdings_code_point_is_written_as_the_symbol_hancom_draws() {
    assert_eq!(markdown(&text("\u{F0E8} next")), "\u{1F87A} next\n");
}

#[test]
fn a_run_whose_shape_names_the_symbol_font_writes_its_codes_as_symbol_glyphs() {
    let head = header()
        .replace(
            "</hh:fontface></hh:fontfaces>",
            "</hh:fontface><hh:fontface lang=\"LATIN\"><hh:font id=\"0\" face=\"Arial\"/>\
<hh:font id=\"1\" face=\"Symbol\"/></hh:fontface></hh:fontfaces>",
        )
        .replace(
            "<hh:charPr id=\"1\"><hh:fontRef hangul=\"0\"/>",
            "<hh:charPr id=\"1\"><hh:fontRef hangul=\"0\" latin=\"1\"/>",
        );
    let body = p(&format!(
        "{}{}",
        run(1, &t("\u{F061}")),
        run(0, &t(" \u{F0A7}"))
    ));
    let bytes = package(&head, &[section(&body)], "", &[]);
    assert_eq!(
        crate::to_markdown(&bytes).unwrap(),
        "**\u{3B1}** \u{25AA}\n"
    );
}

fn chart_space(chart: &str) -> String {
    format!(
        "<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><c:chart>{chart}</c:chart></c:chartSpace>"
    )
}

#[test]
fn a_chart_reads_its_part_once_where_the_switch_falls_back_to_its_ole_copy() {
    let ser = "<c:ser><c:tx><c:v>A</c:v></c:tx><c:cat><c:strLit><c:pt idx=\"0\"><c:v>x</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:pt idx=\"0\"><c:v>9.5</c:v></c:pt></c:numLit></c:val></c:ser>";
    let part = chart_space(&format!(
        "<c:plotArea><c:barChart>{ser}</c:barChart></c:plotArea>"
    ));
    let caption = "<hp:caption side=\"BOTTOM\"><hp:subList><hp:p><hp:run><hp:t>Figure 1</hp:t></hp:run></hp:p></hp:subList></hp:caption>";
    let switch = format!(
        "<hp:switch><hp:case hp:required-namespace=\"http://www.hancom.co.kr/hwpml/2016/ooxmlchart\"><hp:chart chartIDRef=\"Chart/chart1.xml\">{caption}</hp:chart></hp:case><hp:default><hp:ole binaryItemIDRef=\"ole1\">{caption}</hp:ole></hp:default></hp:switch>"
    );
    let items = "<opf:item id=\"ole1\" href=\"BinData/ole1.ole\" isEmbeded=\"1\"/>";
    let bytes = package(
        &header(),
        &[section(&p(&run(0, &(t("Sales") + &switch))))],
        items,
        &[("Chart/chart1.xml", part.as_bytes())],
    );
    assert_eq!(
        crate::to_markdown(&bytes).unwrap(),
        "Sales\n\n|  | A |\n| --- | --- |\n| x | 9.5 |\n\nFigure 1\n"
    );
}

#[test]
fn an_ole_object_is_the_chart_its_storage_keeps_and_a_switch_falls_back_to_it() {
    use crate::fixture::SheetCell::Empty;
    use crate::fixture::SheetCell::Number;
    use crate::fixture::SheetCell::Text;
    let sheet = crate::fixture::vt_chart(&[&[Empty, Text("A")], &[Text("x"), Number(2.0)]]);
    let storage = crate::fixture::compound_streams(&[("Contents", &sheet)]);
    let mut prefixed = u32::try_from(storage.len()).unwrap().to_le_bytes().to_vec();
    prefixed.extend(&storage);
    let items = "<opf:item id=\"ole1\" href=\"BinData/ole1.ole\" isEmbeded=\"0\"/><opf:item id=\"ole2\" href=\"BinData/ole2.OLE\" isEmbeded=\"1\"/>";
    let alone = "<hp:ole binaryItemIDRef=\"ole1\"/>";
    let switch = "<hp:switch><hp:case hp:required-namespace=\"http://www.hancom.co.kr/hwpml/2016/ooxmlchart\"><hp:chart chartIDRef=\"Chart/chart9.xml\"/></hp:case><hp:default><hp:ole binaryItemIDRef=\"ole1\"/></hp:default></hp:switch>";
    let other = "<hp:ole binaryItemIDRef=\"ole2\"/>";
    let table = "|  | A |\n| --- | --- |\n| x | 2 |\n";
    for body in [alone, switch] {
        let bytes = package(
            &header(),
            &[section(&p(&run(0, &(t("Sales") + body + other))))],
            items,
            &[
                ("BinData/ole1.ole", &prefixed),
                ("BinData/ole2.OLE", b"not a storage"),
            ],
        );
        assert_eq!(
            crate::to_markdown(&bytes).unwrap(),
            format!("Sales\n\n{table}")
        );
    }
}

#[test]
fn a_chart_shows_its_title_in_bold_numbers_unnamed_series_and_labels_its_other_axes() {
    let title = |text: &str| {
        format!(
            "<c:title><c:tx><c:rich><a:p><a:r><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx></c:title>"
        )
    };
    let ser = |value: &str| {
        format!(
            "<c:ser><c:val><c:numLit><c:pt idx=\"0\"><c:v>{value}</c:v></c:pt></c:numLit></c:val></c:ser>"
        )
    };
    let part = chart_space(&format!(
        "{}<c:plotArea><c:lineChart>{}{}</c:lineChart><c:catAx>{}</c:catAx><c:valAx>{}</c:valAx></c:plotArea>",
        title("Trend"),
        ser("1"),
        ser("2"),
        title("Year"),
        title("Won")
    ));
    let bytes = package(
        &header(),
        &[section(&p(&run(
            0,
            "<hp:chart chartIDRef=\"Chart/chart1.xml\"/>",
        )))],
        "",
        &[("Chart/chart1.xml", part.as_bytes())],
    );
    assert_eq!(
        crate::to_markdown(&bytes).unwrap(),
        "**Trend**\n\n| Year | Series 1 | Series 2 |\n| --- | --- | --- |\n|  | 1 | 2 |\n\n*Value axis:* Won\n"
    );
}

#[test]
fn a_chart_whose_part_is_missing_or_not_a_chart_adds_nothing() {
    let chart =
        "<hp:chart chartIDRef=\"Chart/chart1.xml\"/><hp:chart chartIDRef=\"Chart/chart2.xml\"/>";
    let bytes = package(
        &header(),
        &[section(&p(&run(0, &(t("a") + chart))))],
        "",
        &[("Chart/chart2.xml", b"<other/>")],
    );
    assert_eq!(crate::to_markdown(&bytes).unwrap(), "a\n");
}

#[test]
fn a_chart_case_whose_part_is_missing_gives_the_default_branch() {
    let switch = "<hp:switch><hp:case hp:required-namespace=\"http://www.hancom.co.kr/hwpml/2016/ooxmlchart\"><hp:chart chartIDRef=\"Chart/chart9.xml\"/></hp:case><hp:default><hp:pic><hc:img binaryItemIDRef=\"image1\"/></hp:pic></hp:default></hp:switch>";
    let items = "<opf:item id=\"image1\" href=\"BinData/image1.png\" isEmbeded=\"1\"/>";
    let bytes = package(&header(), &[section(&p(&run(0, switch)))], items, &[]);
    assert_eq!(
        crate::to_markdown(&bytes).unwrap(),
        "![](BinData/image1.png)\n"
    );
}

#[test]
fn text_that_change_tracking_marks_deleted_is_left_out_and_inserted_text_stays() {
    let first = run(
        0,
        "<hp:t>keep <hp:deleteBegin Id=\"1\" TcId=\"3\"/>gone</hp:t>",
    );
    let second = run(
        0,
        "<hp:t> also gone<hp:deleteEnd Id=\"1\" TcId=\"3\" paraend=\"0\"/>and <hp:insertBegin Id=\"2\" TcId=\"4\"/>new<hp:insertEnd Id=\"2\" TcId=\"4\" paraend=\"0\"/></hp:t>",
    );
    assert_eq!(markdown(&p(&(first + &second))), "keep and new\n");
}

#[test]
fn a_deletion_that_never_ends_deletes_nothing() {
    let start = text("a<hp:deleteBegin Id=\"7\" TcId=\"1\"/>b");
    let rest = text("c<hp:deleteEnd Id=\"8\" TcId=\"1\" paraend=\"0\"/>d");
    assert_eq!(markdown(&(start + &rest)), "ab\n\ncd\n");
}

#[test]
fn a_deletion_end_before_its_begin_deletes_nothing() {
    let first = text("a<hp:deleteEnd Id=\"7\" TcId=\"1\" paraend=\"0\"/>b");
    let second = text("c<hp:deleteBegin Id=\"7\" TcId=\"1\"/>d");
    assert_eq!(markdown(&(first + &second)), "ab\n\ncd\n");
}

#[test]
fn a_reused_deletion_id_deletes_only_up_to_the_end_that_follows() {
    let first = text("a<hp:deleteBegin Id=\"7\"/>b<hp:deleteEnd Id=\"7\"/>c");
    let second = text("d<hp:deleteBegin Id=\"7\"/>e");
    assert_eq!(markdown(&(first + &second)), "ac\n\nde\n");
}

#[test]
fn a_deletion_ends_only_in_its_own_list() {
    let inner = table(&[vec![cell(0, 0, 1, 1, "x<hp:deleteEnd Id=\"7\"/>y")]]);
    let start = p(&run(
        0,
        &format!("<hp:t>a<hp:deleteBegin Id=\"7\"/>b</hp:t>{inner}"),
    ));
    let rest = text("c");
    assert_eq!(markdown(&(start + &rest)), "ab\n\nxy\n\nc\n");
}

#[test]
fn a_deletion_drops_the_tables_and_whole_paragraphs_it_spans() {
    let inner = table(&[vec![cell(0, 0, 1, 1, "old")]]);
    let start = p(&run(
        0,
        &format!("<hp:t>a<hp:deleteBegin Id=\"7\" TcId=\"1\"/>b</hp:t>{inner}"),
    ));
    let middle = text("gone");
    let end = p(&run(
        0,
        "<hp:t>c<hp:deleteEnd Id=\"7\" TcId=\"1\" paraend=\"0\"/>d</hp:t>",
    ));
    assert_eq!(markdown(&(start + &middle + &end)), "a\n\nd\n");
}

fn master_page(id: &str, kind: &str, page: u32, words: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><masterPage {ns} id=\"{id}\" type=\"{kind}\" pageNumber=\"{page}\">{}</masterPage>",
        sub_list(&text(words)),
        ns = crate::hwpx::fixture::namespaces()
    )
}

fn with_master_pages(masters: &[(&str, String)], sections: &[String]) -> String {
    let items: String = masters
        .iter()
        .map(|(id, _)| {
            format!(
                "<opf:item id=\"{id}\" href=\"Contents/{id}.xml\" media-type=\"application/xml\"/>"
            )
        })
        .collect();
    let names: Vec<String> = masters
        .iter()
        .map(|(id, _)| format!("Contents/{id}.xml"))
        .collect();
    let extra: Vec<(&str, &[u8])> = names
        .iter()
        .zip(masters)
        .map(|(name, (_, xml))| (name.as_str(), xml.as_bytes()))
        .collect();
    crate::to_markdown(&package(&header(), sections, &items, &extra)).unwrap()
}

fn master_refs(ids: &[&str]) -> String {
    let refs: String = ids
        .iter()
        .map(|id| format!("<hp:masterPage idRef=\"{id}\"/>"))
        .collect();
    format!("<hp:secPr>{refs}</hp:secPr>{}", t("first words"))
}

fn shown_master_pages(markdown: &str) -> Vec<&str> {
    markdown
        .split("<!-- page ")
        .skip(1)
        .map(|page| {
            page.split("<!-- master page -->\n")
                .nth(1)
                .map_or("", |rest| rest.split('\n').next().unwrap_or(""))
        })
        .collect()
}

#[test]
fn master_pages_apply_by_their_type_in_each_section() {
    let masters = [
        ("m0", master_page("m0", "EVEN", 0, "even")),
        ("m1", master_page("m1", "ODD", 0, "odd")),
        ("m2", master_page("m2", "LAST_PAGE", 0, "last")),
        ("m3", master_page("m3", "OPTIONAL_PAGE", 1, "first")),
        ("m4", master_page("m4", "BOTH", 0, "both")),
    ];
    let first = section_with(
        &(section_break_page("two") + &section_break_page("three")),
        &master_refs(&["m0", "m1", "m2"]),
    );
    let second = section_with(&section_break_page("five"), &master_refs(&["m4", "m3"]));
    let md = with_master_pages(&masters, &[first, second]);
    assert_eq!(
        shown_master_pages(&md),
        ["odd", "even", "last", "first", "both"],
        "{md}"
    );
}

#[test]
fn a_page_hiding_of_the_master_page_leaves_it_out() {
    let masters = [("m0", master_page("m0", "BOTH", 0, "back"))];
    let hide = "<hp:ctrl><hp:pageHiding hideMasterPage=\"1\"/></hp:ctrl>";
    let body = format!(
        "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\" pageBreak=\"1\">{}</hp:p>",
        run(0, &(hide.to_string() + &t("two")))
    );
    let md = with_master_pages(&masters, &[section_with(&body, &master_refs(&["m0"]))]);
    assert_eq!(shown_master_pages(&md), ["back", ""], "{md}");
}

fn laid_out(words: &str, lines: &[i32]) -> String {
    let segments: String = lines
        .iter()
        .map(|vertical| format!("<hp:lineseg vertpos=\"{vertical}\" flags=\"393216\"/>"))
        .collect();
    format!(
        "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\">{}<hp:linesegarray>{segments}</hp:linesegarray></hp:p>",
        run(0, &t(words))
    )
}

#[test]
fn pages_and_columns_come_from_the_vertical_positions_of_the_lines() {
    let columns = format!(
        "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\">{}<hp:linesegarray><hp:lineseg vertpos=\"0\" flags=\"0\"/></hp:linesegarray></hp:p>",
        run(
            0,
            &("<hp:ctrl><hp:colPr type=\"NEWSPAPER\" colCount=\"2\"/></hp:ctrl>".to_string()
                + &t("left"))
        )
    );
    let body = columns
        + &laid_out("more", &[3000])
        + &laid_out("right", &[0, 3000])
        + &laid_out("next page", &[0])
        + &laid_out("across", &[2000, 0]);
    let md = markdown(&body);
    let pages: Vec<&str> = md
        .split("<!-- page ")
        .skip(1)
        .map(|page| page.lines().nth(2).unwrap_or(""))
        .collect();
    assert_eq!(pages, ["left", "next page"], "{md}");
}

#[test]
fn a_line_without_a_vertical_position_starts_nothing_and_column_counts_are_bounded() {
    let unplaced = "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\"><hp:run charPrIDRef=\"0\"><hp:t>unplaced</hp:t></hp:run><hp:linesegarray><hp:lineseg flags=\"0\"/></hp:linesegarray></hp:p>";
    let md = markdown(&(laid_out("one", &[0, 5000]) + unplaced + &laid_out("two", &[6000])));
    assert!(!md.contains("<!-- page "), "{md}");
    let many = format!(
        "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\">{}<hp:linesegarray><hp:lineseg vertpos=\"0\" flags=\"0\"/><hp:lineseg vertpos=\"5000\" flags=\"0\"/></hp:linesegarray></hp:p>",
        run(
            0,
            &("<hp:ctrl><hp:colPr type=\"NEWSPAPER\" colCount=\"4294967295\"/></hp:ctrl>"
                .to_string()
                + &t("first"))
        )
    );
    let mut body = many;
    for _ in 0..255 {
        body += &laid_out("next", &[0, 5000]);
    }
    let md = markdown(&body);
    assert!(md.contains("<!-- page 2 -->"), "{md}");
}

#[test]
fn a_footnote_reference_carries_the_marks_of_its_section() {
    let marks = "<hp:secPr><hp:footNotePr><hp:autoNumFormat type=\"DIGIT\" prefixChar=\"\" suffixChar=\")\"/></hp:footNotePr><hp:endNotePr><hp:autoNumFormat type=\"DIGIT\" prefixChar=\"\u{BB38}\" suffixChar=\"\u{FF09}\"/></hp:endNotePr></hp:secPr>";
    let foot = format!(
        "<hp:ctrl><hp:footNote>{}</hp:footNote></hp:ctrl>",
        sub_list(&text("foot"))
    );
    let end = format!(
        "<hp:ctrl><hp:endNote>{}</hp:endNote></hp:ctrl>",
        sub_list(&text("end"))
    );
    let body = section_with(&p(&run(0, &(t("a") + &foot + &t(" b") + &end))), marks);
    assert_eq!(
        crate::to_markdown(&build(&[body])).unwrap(),
        "a[^1]) b\u{BB38}[^2]\u{FF09}\n\n[^1]: foot\n[^2]: end\n"
    );
}

#[test]
fn a_note_mark_is_one_character_however_long_its_attribute() {
    let long = ")".repeat(10_000);
    let marks = format!(
        "<hp:secPr><hp:footNotePr><hp:autoNumFormat prefixChar=\"\u{1}{long}\" suffixChar=\"{long}\"/></hp:footNotePr></hp:secPr>"
    );
    let foot = format!(
        "<hp:ctrl><hp:footNote>{}</hp:footNote></hp:ctrl>",
        sub_list(&text("foot"))
    );
    let body = section_with(&p(&run(0, &(t("a") + &foot))), &marks);
    assert_eq!(
        crate::to_markdown(&build(&[body])).unwrap(),
        "a)[^1])\n\n[^1]: foot\n"
    );
}

#[test]
fn finished_lists_hold_no_room_beyond_their_items() {
    let rows = vec![
        vec![cell(0, 0, 1, 1, "a"), cell(1, 0, 1, 1, "b")],
        vec![cell(0, 1, 1, 1, "c")],
    ];
    let document = read_document(&one(&p(&run(0, &table(&rows)))));
    let paragraphs = &document.sections[0].paragraphs;
    assert_eq!(paragraphs.capacity(), paragraphs.len());
    let crate::source::Inline::Control(control) = &paragraphs[0].content[0] else {
        panic!("no control");
    };
    let Control::Table(table) = &**control else {
        panic!("no table");
    };
    assert_eq!(table.cells.capacity(), table.cells.len());
    for cell in &table.cells {
        assert_eq!(cell.paragraphs.capacity(), cell.paragraphs.len());
        for paragraph in &cell.paragraphs {
            assert_eq!(paragraph.content.capacity(), paragraph.content.len());
        }
    }
}

#[test]
fn a_converted_table_holds_no_room_beyond_its_cells_and_blocks() {
    let rows = vec![
        vec![cell(0, 0, 1, 1, "a"), cell(1, 0, 1, 1, "b")],
        vec![cell(0, 1, 1, 1, "c")],
    ];
    let source = read_document(&one(&p(&run(0, &table(&rows)))));
    let document = crate::convert::convert(&source, &mut Budget::unlimited()).unwrap();
    let Some(converted) = document.blocks.iter().find_map(|block| match block {
        crate::model::Block::Table(table) => Some(table),
        _ => None,
    }) else {
        panic!("no table: {:?}", document.blocks);
    };
    for row in &converted.rows {
        assert_eq!(row.cells.capacity(), row.cells.len());
        for cell in &row.cells {
            assert_eq!(cell.blocks.capacity(), cell.blocks.len());
            for block in &cell.blocks {
                if let crate::model::Block::Paragraph(paragraph) = block {
                    assert_eq!(paragraph.inlines.capacity(), paragraph.inlines.len());
                }
            }
        }
    }
}

fn floating(edge: &str, offset: u32) -> String {
    let rect = format!(
        "<hp:rect><hp:sz width=\"100\" height=\"1000\"/><hp:pos treatAsChar=\"0\" vertRelTo=\"{edge}\" vertAlign=\"TOP\" vertOffset=\"{offset}\"/><hp:drawText>{}</hp:drawText></hp:rect>",
        sub_list(&text("box"))
    );
    let page =
        "<hp:secPr><hp:pagePr><hp:margin top=\"2000\" header=\"1000\"/></hp:pagePr></hp:secPr>";
    format!(
        "<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\">{}<hp:linesegarray><hp:lineseg vertpos=\"5000\" flags=\"393216\"/></hp:linesegarray></hp:p>",
        run(0, &(page.to_string() + &t("body") + &rect))
    )
}

#[test]
fn a_shape_that_floats_above_the_first_line_of_its_paragraph_comes_before_the_paragraph() {
    assert_eq!(markdown(&floating("PAGE", 4000)), "box\n\nbody\n");
    assert_eq!(markdown(&floating("PAGE", 4500)), "body\n\nbox\n");
    assert_eq!(markdown(&floating("PAPER", 7000)), "box\n\nbody\n");
    assert_eq!(markdown(&floating("PAPER", 7500)), "body\n\nbox\n");
}

#[test]
fn a_table_split_between_rows_passes_the_pages_its_rows_fill() {
    let rows: Vec<Vec<String>> = (0..6)
        .map(|row| {
            vec![cell(0, row, 1, 1, &format!("r{row}")).replace(
                "<hp:cellAddr",
                "<hp:cellSz width=\"100\" height=\"4000\"/><hp:cellAddr",
            )]
        })
        .collect();
    let split = table(&rows).replace("<hp:tbl ", "<hp:tbl pageBreak=\"CELL\" ");
    let page = "<hp:secPr><hp:pagePr width=\"8000\" height=\"10000\"><hp:margin top=\"0\" header=\"0\" bottom=\"0\" footer=\"0\"/></hp:pagePr></hp:secPr>";
    let line = |vertical: u32| {
        format!(
            "<hp:linesegarray><hp:lineseg vertpos=\"{vertical}\" flags=\"393216\"/></hp:linesegarray>"
        )
    };
    let body = p(&(run(0, &(page.to_string() + &split)) + &line(1000)))
        + &p(&(run(0, &t("after")) + &line(500)));
    let markdown = markdown(&body);
    let at = markdown.find("\n\nafter").unwrap();
    assert!(markdown[..at].ends_with("<!-- page 3 -->"), "{markdown}");
}

#[test]
fn a_row_whose_lines_reach_below_its_stored_height_takes_the_height_of_its_lines() {
    let markdown = markdown(&laid_out_rows("<hp:tc hasMargin=\"1\">", ""));
    let at = markdown.find("\n\nafter").unwrap();
    assert!(markdown[..at].ends_with("<!-- page 3 -->"), "{markdown}");
}

#[test]
fn a_cell_without_its_own_margins_takes_the_tables_inner_margins() {
    let inner = "<hp:inMargin left=\"0\" right=\"0\" top=\"0\" bottom=\"0\"/>";
    let markdown = markdown(&laid_out_rows("<hp:tc hasMargin=\"0\">", inner));
    let at = markdown.find("\n\nafter").unwrap();
    assert!(markdown[..at].ends_with("<!-- page 2 -->"), "{markdown}");
}

fn laid_out_rows(cell_start: &str, inner_margin: &str) -> String {
    let rows: Vec<Vec<String>> = (0..6)
        .map(|row| {
            vec![cell(0, row, 1, 1, &format!("r{row}"))
                .replace(
                    "<hp:cellAddr",
                    "<hp:cellSz width=\"100\" height=\"1000\"/><hp:cellAddr",
                )
                .replace(
                    "</hp:run></hp:p>",
                    "</hp:run><hp:linesegarray><hp:lineseg vertpos=\"0\" vertsize=\"3000\"/></hp:linesegarray></hp:p>",
                )
                .replace("<hp:tc>", cell_start)
                .replace(
                    "<hp:cellAddr",
                    "<hp:cellMargin left=\"0\" right=\"0\" top=\"500\" bottom=\"500\"/><hp:cellAddr",
                )]
        })
        .collect();
    let split = table(&rows)
        .replace("<hp:tbl ", "<hp:tbl pageBreak=\"CELL\" ")
        .replacen("<hp:tr>", &format!("{inner_margin}<hp:tr>"), 1);
    let page = "<hp:secPr><hp:pagePr width=\"8000\" height=\"10000\"><hp:margin top=\"0\" header=\"0\" bottom=\"0\" footer=\"0\"/></hp:pagePr></hp:secPr>";
    let line = |vertical: u32| {
        format!(
            "<hp:linesegarray><hp:lineseg vertpos=\"{vertical}\" flags=\"393216\"/></hp:linesegarray>"
        )
    };
    p(&(run(0, &(page.to_string() + &split)) + &line(1000)))
        + &p(&(run(0, &t("after")) + &line(500)))
}

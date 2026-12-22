use super::*;
use crate::limits::Limits;

const HP: &str = "http://www.hancom.co.kr/hwpml/2011/paragraph";

fn parse(text: &str) -> Tree<'_> {
    Tree::parse(text.as_bytes(), 64, &mut Budget::unlimited(), &["t"]).unwrap()
}

fn names(element: Element<'_>) -> Vec<String> {
    element.elements().map(|e| e.name().to_string()).collect()
}

#[test]
fn elements_attributes_and_text_are_read_in_order() {
    let text = format!(
        "<hp:p xmlns:hp=\"{HP}\" a=\"1\" x:b=\"2\" xmlns:x=\"urn:x\"><hp:t>one</hp:t><hp:t>two</hp:t></hp:p>"
    );
    let tree = parse(&text);
    let root = tree.root().unwrap();
    assert!(root.is(Ns::Paragraph, "p"));
    assert_eq!(root.attribute("a"), Some("1"));
    assert_eq!(root.attribute("b"), Some("2"));
    assert_eq!(root.attribute("c"), None);
    assert_eq!(names(root), ["t", "t"]);
    assert_eq!(root.child(Ns::Paragraph, "t").unwrap().text(), "one");
}

#[test]
fn a_namespace_is_matched_by_uri_whatever_the_prefix_and_year() {
    for uri in [
        HP,
        "http://www.hancom.co.kr/hwpml/2016/paragraph",
        "http://www.hancom.co.kr/hwpml/2010/paragraph",
    ] {
        let text = format!("<zz:p xmlns:zz=\"{uri}\"/>");
        let tree = parse(&text);
        assert_eq!(tree.root().unwrap().ns(), Ns::Paragraph, "{uri}");
    }
    let tree = parse("<p xmlns=\"http://www.hancom.co.kr/hwpml/2011/section\"/>");
    assert_eq!(tree.root().unwrap().ns(), Ns::Section);
    let tree = parse("<hp:p/>");
    assert_eq!(tree.root().unwrap().ns(), Ns::Other);
    let tree = parse("<p/>");
    assert_eq!(tree.root().unwrap().ns(), Ns::None);
}

#[test]
fn a_prefix_declared_in_an_element_ends_with_it() {
    let text = format!("<r><a:x xmlns:a=\"{HP}\"/><a:y/></r>");
    let tree = parse(&text);
    let kinds: Vec<Ns> = tree.root().unwrap().elements().map(Element::ns).collect();
    assert_eq!(kinds, [Ns::Paragraph, Ns::Other]);
}

#[test]
fn whitespace_between_elements_is_dropped_but_not_inside_a_kept_element() {
    let tree = parse("<r>\n  <a/>\n  <t> </t>\n</r>");
    let root = tree.root().unwrap();
    assert_eq!(root.children().count(), 2);
    assert_eq!(root.child(Ns::None, "t").unwrap().text(), " ");
}

#[test]
fn entities_character_references_and_cdata_become_text() {
    let tree = parse("<t>a&amp;b&#x41;&#66;<![CDATA[<c>]]>&unknown;</t>");
    assert_eq!(tree.root().unwrap().text(), "a&bAB<c>");
    let tree = parse("<t v=\"&lt;&quot;\"/>");
    assert_eq!(tree.root().unwrap().attribute("v"), Some("<\""));
}

#[test]
fn control_characters_are_dropped_from_text() {
    let tree = parse("<t>a\u{1}b\tc</t>");
    assert_eq!(tree.root().unwrap().text(), "ab\tc");
}

#[test]
fn a_document_type_is_refused() {
    let error = Tree::parse(b"<!DOCTYPE r []><r/>", 64, &mut Budget::unlimited(), &[]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn a_part_cut_after_its_root_began_keeps_what_was_read() {
    let tree = parse("<r><a><b/><c>x");
    let root = tree.root().unwrap();
    assert_eq!(names(root), ["a"]);
    assert_eq!(names(root.child(Ns::None, "a").unwrap()), ["b", "c"]);
    let tree = parse("<r><a></b><c/></r>");
    assert_eq!(names(tree.root().unwrap()), ["a"]);
}

#[test]
fn a_part_without_a_root_is_damaged() {
    for text in ["", "plain text", "<!-- x -->", "<"] {
        let error = Tree::parse(text.as_bytes(), 64, &mut Budget::unlimited(), &[]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Damaged, "{text:?}");
    }
}

#[test]
fn a_second_root_ends_the_part() {
    let tree = parse("<r/><s/>");
    assert_eq!(tree.root().unwrap().name(), "r");
}

#[test]
fn a_byte_order_mark_and_invalid_utf8_are_tolerated() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(b"<t>a\xFFb</t>");
    let tree = Tree::parse(&bytes, 64, &mut Budget::unlimited(), &[]).unwrap();
    assert_eq!(tree.root().unwrap().text(), "a\u{FFFD}b");
}

#[test]
fn nesting_past_the_depth_limit_fails_with_limit_exceeded() {
    let depth = 64 * 16 + 40;
    let text = format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
    let error = Tree::parse(text.as_bytes(), 64, &mut Budget::unlimited(), &[]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
    let text = format!("{}{}", "<a>".repeat(100), "</a>".repeat(100));
    assert!(Tree::parse(text.as_bytes(), 64, &mut Budget::unlimited(), &[]).is_ok());
}

fn records(count: u64) -> Budget {
    Budget::new(&Limits {
        max_records: count,
        ..Limits::default()
    })
}

#[test]
fn every_node_counts_against_the_record_budget() {
    let text = "<r><a x=\"1\" y=\"2\"/><b/>text</r>";
    Tree::parse(text.as_bytes(), 64, &mut records(6), &[]).unwrap();
    let error = Tree::parse(text.as_bytes(), 64, &mut records(5), &[]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn namespace_declarations_count_against_the_record_budget() {
    let declarations: String = (0..50)
        .map(|n| format!(" xmlns:p{n}=\"urn:{n}\""))
        .collect();
    let text = format!("<r{declarations}/>");
    let error = Tree::parse(text.as_bytes(), 64, &mut records(40), &[]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
    Tree::parse(text.as_bytes(), 64, &mut records(51), &[]).unwrap();
}

#[test]
fn every_node_is_charged_to_the_memory_budget() {
    let text = format!("<r>{}</r>", "<a x=\"yyyy\">zzzz</a>".repeat(100));
    let small = |bytes: u64| {
        Budget::new(&Limits {
            max_memory_bytes: bytes,
            ..Limits::default()
        })
    };
    let error = Tree::parse(text.as_bytes(), 64, &mut small(4096), &[]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
    Tree::parse(text.as_bytes(), 64, &mut small(1 << 20), &[]).unwrap();
}

#[test]
fn an_attribute_is_read_however_it_is_spelled() {
    let tree = parse(
        "<r a = \"1\"\n\tb='two \"2\"' c=\"x&amp;y&#65;\" d=\"p\tq\nr\" e=\"k\u{1}l\u{FFFE}m\" f=\"\" g=\"가>나\"/>",
    );
    let root = tree.root().unwrap();
    assert_eq!(root.attribute("a"), Some("1"));
    assert_eq!(root.attribute("b"), Some("two \"2\""));
    assert_eq!(root.attribute("c"), Some("x&yA"));
    assert_eq!(root.attribute("d"), Some("p q r"));
    assert_eq!(root.attribute("e"), Some("klm"));
    assert_eq!(root.attribute("f"), Some(""));
    assert_eq!(root.attribute("g"), Some("가>나"));
}

#[test]
fn an_attribute_with_an_unknown_entity_keeps_its_spelling() {
    let tree = parse("<r a=\"x&nope;y\"/>");
    assert_eq!(tree.root().unwrap().attribute("a"), Some("x&nope;y"));
}

#[test]
fn a_malformed_attribute_ends_the_part_where_it_stands() {
    for (broken, reason) in [
        ("<r><a x=\"1\" y/></r>", "directly followed by `=`"),
        ("<r><a x=\"1\" y z=\"2\"/></r>", "directly followed by `=`"),
        ("<r><a x=\"1\" y=2/></r>", "must be enclosed"),
        ("<r><a x=\"1\" y=/></r>", "followed by an attribute value"),
        ("<r><a x=\"1\" y= /></r>", "followed by an attribute value"),
    ] {
        let tree = parse(broken);
        assert_eq!(tree.root().unwrap().children().count(), 0, "{broken}");
        let alone = broken.strip_prefix("<r>").unwrap();
        let error = Tree::parse(alone.as_bytes(), 64, &mut Budget::unlimited(), &[]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Damaged, "{broken}");
        assert!(error.to_string().contains(reason), "{broken}: {error}");
    }
}

#[test]
fn text_around_references_and_comments_is_one_run() {
    let tree = parse("<r><t>a&amp;b<!-- c -->d<![CDATA[<e>]]>&#x46;</t><t>g</t></r>");
    let root = tree.root().unwrap();
    let first = root.child(Ns::None, "t").unwrap();
    assert_eq!(first.children().count(), 1);
    assert_eq!(first.text(), "a&bd<e>F");
    assert_eq!(root.elements().nth(1).unwrap().text(), "g");
}

fn smallest_memory_limit(text: &str) -> u64 {
    let parses = |bytes: u64| {
        let limits = Limits {
            max_memory_bytes: bytes,
            ..Limits::default()
        };
        Tree::parse(text.as_bytes(), 64, &mut Budget::new(&limits), &["t"]).is_ok()
    };
    (0..4096).find(|bytes| parses(*bytes)).unwrap()
}

#[test]
fn a_changed_value_is_charged_like_an_unchanged_one() {
    assert_eq!(
        smallest_memory_limit("<r a=\"x y\"><t>k l</t></r>"),
        smallest_memory_limit("<r a=\"x&#32;y\"><t>k&#32;l</t></r>")
    );
}

use super::*;

#[test]
fn a_prefix_and_one_number_from_1_to_9_is_a_level() {
    for (name, expected) in [
        ("\u{CC28}\u{B840} 1", Some(1)),
        ("\u{CC28}\u{B840}1", Some(1)),
        ("\u{BAA9}\u{CC28}  7", Some(7)),
        ("TOC 2", Some(2)),
        ("toc9", Some(9)),
        (" Contents 3 ", Some(3)),
        ("\u{CC28}\u{B840} \u{AC1C}\u{C694} 2", Some(2)),
    ] {
        assert_eq!(level(name), expected, "{name}");
    }
}

#[test]
fn anything_else_after_the_prefix_is_no_level() {
    for name in [
        "contents page 2",
        "TOC Heading",
        "TOC 0",
        "TOC 10",
        "TOC 1.1",
        "TOC",
        "toc 2 extra",
        "\u{BAA9}\u{CC28}1.1",
        "table of contents 1",
    ] {
        assert_eq!(level(name), None, "{name}");
    }
}

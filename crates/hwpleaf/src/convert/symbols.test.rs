use super::*;

#[test]
fn wingdings_code_points_become_the_symbols_they_draw() {
    assert_eq!(
        readable("\u{F0A7} one \u{F0E8} two \u{F0FC} \u{F0FE} \u{F076} \u{F06C}"),
        "\u{25AA} one \u{1F87A} two \u{2713} \u{1F5F9} \u{2756} \u{26AB}"
    );
}

#[test]
fn the_wingdings_space_is_a_space() {
    assert_eq!(readable("a\u{F020}b"), "a b");
}

#[test]
fn code_points_outside_the_wingdings_range_stay() {
    for text in [
        "\u{F01F}",
        "\u{F100}",
        "\u{F07F}",
        "\u{F0FF}",
        "\u{F02B1}",
        "plain",
    ] {
        assert_eq!(readable(text), text);
    }
}

#[test]
fn text_without_wingdings_is_not_copied() {
    assert!(matches!(readable("plain text"), Cow::Borrowed(_)));
}

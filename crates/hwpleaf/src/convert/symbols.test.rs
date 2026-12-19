use super::*;

fn wingdings(text: &str) -> Cow<'_, str> {
    readable(text, SymbolFont::Wingdings)
}

#[test]
fn wingdings_codes_become_the_symbols_they_draw() {
    assert_eq!(
        wingdings("\u{F0A7} one \u{F0E8} two \u{F0FC} \u{F0FE} \u{F076} \u{F06C} \u{F077}"),
        "\u{25AA} one \u{1F87A} two \u{2713} \u{1F5F9} \u{2756} \u{26AB} \u{1F799}"
    );
}

#[test]
fn the_wingdings_space_is_a_space() {
    assert_eq!(wingdings("a\u{F020}b"), "a b");
}

#[test]
fn symbol_codes_become_the_symbols_they_draw() {
    assert_eq!(
        readable("\u{F061} \u{F0B3} \u{F0B4}", SymbolFont::Symbol),
        "\u{3B1} \u{2265} \u{D7}"
    );
}

#[test]
fn codes_of_another_symbol_font_stay() {
    let text = "\u{F061} \u{F0A7}";
    assert_eq!(readable(text, SymbolFont::Other), text);
}

#[test]
fn code_points_without_a_known_glyph_stay() {
    for text in [
        "\u{F01F}",
        "\u{F100}",
        "\u{F07F}",
        "\u{F0FF}",
        "\u{F02B0}",
        "plain",
    ] {
        assert_eq!(wingdings(text), text);
    }
}

#[test]
fn text_without_a_known_glyph_is_not_copied() {
    assert!(matches!(wingdings("plain text"), Cow::Borrowed(_)));
}

#[test]
fn hancom_line_drawing_code_points_become_box_drawing_characters() {
    assert_eq!(
        readable(
            "\u{F0806}\u{F080F}\u{F0807}\u{F080F}\u{F0808}\n\u{F0810}a\u{F0810}\n\u{F080C}\u{F080F}\u{F080D}\u{F080F}\u{F080E}",
            SymbolFont::Wingdings
        ),
        "\u{250C}\u{2500}\u{252C}\u{2500}\u{2510}\n\u{2502}a\u{2502}\n\u{2514}\u{2500}\u{2534}\u{2500}\u{2518}"
    );
    assert_eq!(
        readable(
            "\u{F0811}\u{F081A}\u{F0819} \u{F081C}",
            SymbolFont::Wingdings
        ),
        "\u{250F}\u{2501}\u{251B} \u{2508}"
    );
}

#[test]
fn hancom_circled_digits_become_circled_numbers() {
    assert_eq!(
        readable("\u{F0288} \u{F0289} \u{F0291}", SymbolFont::Wingdings),
        "\u{24EA} \u{2460} \u{2468}"
    );
}

#[test]
fn hancom_code_points_with_a_known_glyph_become_its_text_in_any_font() {
    for font in [SymbolFont::Wingdings, SymbolFont::Symbol, SymbolFont::Other] {
        assert_eq!(
            readable(
                "\u{F02B1} intro \u{F02B9} end \u{F0854}title\u{F0855} \u{F03C5} \u{F02FB}",
                font
            ),
            "1\u{20DE} intro 9\u{20DE} end \u{300E}title\u{300F} \u{2610} \u{25B8}"
        );
    }
}

#[test]
fn every_table_is_sorted_for_its_search() {
    assert!(HANCOM.windows(2).all(|pair| pair[0].0 < pair[1].0));
    for table in [&WINGDINGS[..], &SYMBOL[..]] {
        assert!(table.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}

#[test]
fn hancom_quote_marks_become_curly_quotes() {
    assert_eq!(
        readable(
            "\u{F0850}one\u{F0851} \u{F0852}two\u{F0853}",
            SymbolFont::Other
        ),
        "\u{2018}one\u{2019} \u{201C}two\u{201D}"
    );
}

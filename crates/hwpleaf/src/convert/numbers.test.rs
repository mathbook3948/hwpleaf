use super::*;

#[test]
fn every_format_writes_its_signs() {
    let cases = [
        (NumberFormat::Digit, 3, "3"),
        (NumberFormat::CircledDigit, 3, "\u{2462}"),
        (NumberFormat::UpperRoman, 4, "IV"),
        (NumberFormat::LowerRoman, 9, "ix"),
        (NumberFormat::UpperLatin, 2, "B"),
        (NumberFormat::LowerLatin, 27, "aa"),
        (NumberFormat::CircledUpperLatin, 1, "\u{24B6}"),
        (NumberFormat::CircledLowerLatin, 3, "\u{24D2}"),
        (NumberFormat::HangulSyllable, 1, "\u{AC00}"),
        (NumberFormat::HangulSyllable, 15, "\u{AC00}"),
        (NumberFormat::CircledHangulSyllable, 2, "\u{326F}"),
        (NumberFormat::HangulJamo, 3, "\u{3137}"),
        (NumberFormat::CircledHangulJamo, 1, "\u{3260}"),
        (NumberFormat::HangulNumeral, 12, "\u{C2ED}\u{C774}"),
        (NumberFormat::HangulNumeral, 20, "\u{C774}\u{C2ED}"),
        (NumberFormat::Ideograph, 3, "\u{4E09}"),
        (NumberFormat::Ideograph, 10, "\u{5341}"),
        (NumberFormat::Ideograph, 21, "\u{4E8C}\u{5341}\u{4E00}"),
        (NumberFormat::CircledIdeograph, 1, "\u{3280}"),
    ];
    for (format, number, expected) in cases {
        assert_eq!(
            format_number(format, number),
            expected,
            "{format:?} {number}"
        );
    }
}

#[test]
fn a_number_past_the_range_of_a_format_is_written_in_digits() {
    for (format, number) in [
        (NumberFormat::CircledDigit, 21),
        (NumberFormat::UpperRoman, 4000),
        (NumberFormat::UpperRoman, 0),
        (NumberFormat::LowerLatin, 26 * 27 + 1),
        (NumberFormat::CircledIdeograph, 11),
        (NumberFormat::HangulNumeral, 100),
    ] {
        assert_eq!(format_number(format, number), number.to_string());
    }
}

#[test]
fn a_label_fills_the_numbers_of_its_levels() {
    let formats = [
        NumberFormat::Digit,
        NumberFormat::HangulSyllable,
        NumberFormat::LowerRoman,
    ];
    let numbers = [2, 3, 4];
    assert_eq!(label("^1.", &formats, &numbers, 0), "2.");
    assert_eq!(label("(^3)", &formats, &numbers, 2), "(iv)");
    assert_eq!(label("^1.^2", &formats, &numbers, 1), "2.\u{B2E4}");
    assert_eq!(label("^n", &formats, &numbers, 2), "2.\u{B2E4}.iv");
    assert_eq!(label("^N", &formats, &numbers, 0), "2.");
    assert_eq!(label("a^zb^", &formats, &numbers, 0), "a^zb^");
    assert_eq!(label("", &formats, &numbers, 0), "");
}

#[test]
fn a_label_of_a_level_past_the_numbers_uses_zero() {
    assert_eq!(label("^5", &[], &[], 0), "0");
}

#[test]
fn a_label_that_grows_past_the_limit_falls_back_to_the_number() {
    let format = "^1".repeat(100);
    assert_eq!(label(&format, &[NumberFormat::Digit], &[7], 0), "7");
}

#[test]
fn the_tenth_level_has_its_own_sign_in_a_label() {
    let formats = [NumberFormat::Digit; 10];
    let numbers = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    assert_eq!(label("^1.^:", &formats, &numbers, 9), "1.10");
}

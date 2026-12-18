use super::written;
use crate::source::Frame;

#[test]
fn halves_of_a_framed_number_become_its_framed_character_in_any_order() {
    assert_eq!(written("\u{F0289}\u{F0294}", Frame::None), "\u{246B}");
    assert_eq!(written("\u{F0299}\u{F0289}", Frame::Circle), "\u{2470}");
    assert_eq!(written("\u{F029D}\u{F02A8}", Frame::None), "\u{24EC}");
}

#[test]
fn a_framed_number_without_a_framed_character_is_its_digits() {
    assert_eq!(written("\u{F0491}\u{F049C}\u{F04A7}", Frame::Circle), "123");
    assert_eq!(written("\u{F02BA}\u{F02C5}", Frame::Square), "12");
    assert_eq!(written("\u{F02D7}\u{F02E2}", Frame::ReversedSquare), "12");
}

#[test]
fn a_squared_digit_is_the_digit_in_an_enclosing_square() {
    assert_eq!(written("\u{F02B1}", Frame::None), "1\u{20DE}");
    assert_eq!(written("\u{F02CE}", Frame::ReversedSquare), "1\u{20DE}");
    assert_eq!(written("7", Frame::Square), "7\u{20DE}");
}

#[test]
fn digits_in_a_circle_become_the_circled_number() {
    assert_eq!(written("12", Frame::Circle), "\u{246B}");
    assert_eq!(written("0", Frame::Circle), "\u{24EA}");
    assert_eq!(written("21", Frame::Circle), "\u{3251}");
    assert_eq!(written("50", Frame::Circle), "\u{32BF}");
    assert_eq!(written("7", Frame::ReversedCircle), "\u{277C}");
    assert_eq!(written("12", Frame::ReversedCircle), "\u{24EC}");
    assert_eq!(written("30", Frame::ReversedCircle), "\u{325A}");
}

#[test]
fn numbers_past_the_framed_characters_and_unframed_digits_stay_digits() {
    assert_eq!(written("51", Frame::Circle), "51");
    assert_eq!(written("12", Frame::Square), "12");
    assert_eq!(written("12", Frame::None), "12");
    assert_eq!(written("12", Frame::Other), "12");
    assert_eq!(written("+1", Frame::Circle), "+1");
}

#[test]
fn one_character_in_a_circle_is_its_circled_form() {
    assert_eq!(written("\u{AC00}", Frame::Circle), "\u{326E}");
    assert_eq!(written("\u{D558}", Frame::ReversedCircle), "\u{327B}");
    assert_eq!(written("\u{3131}", Frame::Circle), "\u{3260}");
    assert_eq!(written("a", Frame::Circle), "\u{24D0}");
    assert_eq!(written("Z", Frame::Circle), "\u{24CF}");
}

#[test]
fn one_character_without_a_circled_form_takes_an_enclosing_mark() {
    assert_eq!(written("\u{D55C}", Frame::Circle), "\u{D55C}\u{20DD}");
    assert_eq!(written("\u{AC00}", Frame::Square), "\u{AC00}\u{20DE}");
}

#[test]
fn a_character_that_draws_its_own_frame_takes_no_other() {
    assert_eq!(written("\u{2462}", Frame::Circle), "\u{2462}");
    assert_eq!(written("\u{2778}", Frame::Square), "\u{2778}");
    assert_eq!(written("\u{326E}", Frame::Circle), "\u{326E}");
    assert_eq!(written("\u{1F150}", Frame::ReversedCircle), "\u{1F150}");
}

#[test]
fn several_characters_or_other_frames_stay_as_they_are() {
    assert_eq!(
        written("\u{AC00}\u{B098}", Frame::Circle),
        "\u{AC00}\u{B098}"
    );
    assert_eq!(written("\u{AC00}", Frame::Other), "\u{AC00}");
    assert_eq!(written("\u{AC00}", Frame::None), "\u{AC00}");
}

#[test]
fn halves_that_do_not_make_one_number_stay_as_they_are() {
    assert_eq!(written("\u{F0289}", Frame::Circle), "\u{F0289}");
    assert_eq!(
        written("\u{F0289}\u{F02C5}", Frame::None),
        "\u{F0289}\u{F02C5}"
    );
    assert_eq!(
        written("\u{F0292}\u{F0294}", Frame::None),
        "\u{F0292}\u{F0294}"
    );
}

#[test]
fn blanks_around_the_characters_are_dropped() {
    assert_eq!(written("\u{3000} 12 ", Frame::Circle), "\u{246B}");
    assert_eq!(written("\u{3000}", Frame::None), "");
}

#[test]
fn every_digit_run_starts_after_the_one_before_it_ends() {
    let mut runs: Vec<_> = super::DIGITS
        .iter()
        .map(|digits| (digits.first, digits.first + 10 - digits.lowest))
        .collect();
    runs.sort_unstable();
    assert!(runs.windows(2).all(|pair| pair[0].1 <= pair[1].0));
}

use super::numbers::CHOSUNG;
use super::numbers::CIRCLED_DIGIT_BASE;
use super::numbers::CIRCLED_JAMO_BASE;
use super::numbers::CIRCLED_LOWER_BASE;
use super::numbers::CIRCLED_SYLLABLE_BASE;
use super::numbers::CIRCLED_UPPER_BASE;
use super::numbers::GANADA;
use crate::source::Frame;

const ENCLOSING_CIRCLE: char = '\u{20DD}';
const ENCLOSING_SQUARE: char = '\u{20DE}';
const DRAWS_ITS_OWN_FRAME: [std::ops::RangeInclusive<char>; 7] = [
    '\u{2460}'..='\u{24FF}',
    '\u{2776}'..='\u{2793}',
    '\u{3200}'..='\u{32FF}',
    '\u{E000}'..='\u{F8FF}',
    '\u{1F100}'..='\u{1F1FF}',
    '\u{F0000}'..='\u{FFFFD}',
    '\u{100000}'..='\u{10FFFD}',
];

struct Digits {
    first: u32,
    lowest: u32,
    place: u32,
    frame: Frame,
}

const DIGITS: [Digits; 13] = [
    digits(0xF0289, 1, 10, Frame::Circle),
    digits(0xF0292, 0, 1, Frame::Circle),
    digits(0xF029D, 1, 10, Frame::ReversedCircle),
    digits(0xF02A6, 0, 1, Frame::ReversedCircle),
    digits(0xF02B0, 0, 1, Frame::Square),
    digits(0xF02BA, 1, 10, Frame::Square),
    digits(0xF02C3, 0, 1, Frame::Square),
    digits(0xF02CD, 0, 1, Frame::ReversedSquare),
    digits(0xF02D7, 1, 10, Frame::ReversedSquare),
    digits(0xF02E0, 0, 1, Frame::ReversedSquare),
    digits(0xF0491, 1, 100, Frame::Circle),
    digits(0xF049A, 0, 10, Frame::Circle),
    digits(0xF04A4, 0, 1, Frame::Circle),
];

const fn digits(first: u32, lowest: u32, place: u32, frame: Frame) -> Digits {
    Digits {
        first,
        lowest,
        place,
        frame,
    }
}

/// The text of characters laid over one another in `frame`, as the framed character Unicode
/// has for them when it has one, or else as the characters themselves.
pub(super) fn written(text: &str, frame: Frame) -> String {
    let text = text.trim();
    if let Some((frame, number)) = stored_number(text) {
        return framed_number(number, frame).unwrap_or_else(|| number.to_string());
    }
    let number = (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse::<u32>().ok())
        .flatten();
    match number {
        Some(number) => framed_number(number, frame),
        None => framed_character(text, frame),
    }
    .unwrap_or_else(|| text.to_string())
}

fn stored_number(text: &str) -> Option<(Frame, u32)> {
    let mut frame = None;
    let mut number = 0;
    let mut places = Vec::new();
    for character in text.chars() {
        let code = u32::from(character);
        let digits = DIGITS
            .iter()
            .find(|digits| (digits.first..digits.first + 10 - digits.lowest).contains(&code))?;
        if frame.is_some_and(|frame| frame != digits.frame) || places.contains(&digits.place) {
            return None;
        }
        frame = Some(digits.frame);
        places.push(digits.place);
        number += (code - digits.first + digits.lowest) * digits.place;
    }
    places.sort_unstable();
    let whole = [1, 10, 100].starts_with(&places) && !places.is_empty();
    whole.then_some((frame?, number))
}

fn framed_number(number: u32, frame: Frame) -> Option<String> {
    let code = match (frame, number) {
        (Frame::ReversedCircle, 0) => 0x24FF,
        (Frame::ReversedCircle, 1..=10) => 0x2776 + number - 1,
        (Frame::ReversedCircle, 11..=20) => 0x24EB + number - 11,
        (Frame::Circle | Frame::ReversedCircle, _) => circled_number(number)?,
        (Frame::Square | Frame::ReversedSquare, 0..=9) => {
            return Some(format!("{number}{ENCLOSING_SQUARE}"));
        }
        _ => return None,
    };
    char::from_u32(code).map(String::from)
}

fn circled_number(number: u32) -> Option<u32> {
    match number {
        0 => Some(0x24EA),
        1..=20 => Some(CIRCLED_DIGIT_BASE + number - 1),
        21..=35 => Some(0x3251 + number - 21),
        36..=50 => Some(0x32B1 + number - 36),
        _ => None,
    }
}

fn framed_character(text: &str, frame: Frame) -> Option<String> {
    let mut characters = text.chars();
    let (Some(character), None) = (characters.next(), characters.next()) else {
        return None;
    };
    if DRAWS_ITS_OWN_FRAME
        .iter()
        .any(|range| range.contains(&character))
    {
        return None;
    }
    match frame {
        Frame::Circle | Frame::ReversedCircle => Some(
            circled(character)
                .map_or_else(|| format!("{character}{ENCLOSING_CIRCLE}"), String::from),
        ),
        Frame::Square | Frame::ReversedSquare => Some(format!("{character}{ENCLOSING_SQUARE}")),
        Frame::None | Frame::Other => None,
    }
}

fn circled(character: char) -> Option<char> {
    let code = if let Some(index) = position(&GANADA, character) {
        CIRCLED_SYLLABLE_BASE + index
    } else if let Some(index) = position(&CHOSUNG, character) {
        CIRCLED_JAMO_BASE + index
    } else if character.is_ascii_lowercase() {
        CIRCLED_LOWER_BASE + u32::from(character as u8 - b'a')
    } else if character.is_ascii_uppercase() {
        CIRCLED_UPPER_BASE + u32::from(character as u8 - b'A')
    } else {
        return None;
    };
    char::from_u32(code)
}

fn position(table: &[char], character: char) -> Option<u32> {
    let index = table.iter().position(|each| *each == character)?;
    u32::try_from(index).ok()
}

#[cfg(test)]
#[path = "overlap.test.rs"]
mod tests;

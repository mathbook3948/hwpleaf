use crate::source::NumberFormat;

const MAX_LABEL_CHARS: usize = 64;
pub(super) const GANADA: [char; 14] = [
    '가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하',
];
pub(super) const CHOSUNG: [char; 14] = [
    'ㄱ', 'ㄴ', 'ㄷ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅅ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];
pub(super) const CIRCLED_DIGIT_BASE: u32 = 0x2460;
pub(super) const CIRCLED_UPPER_BASE: u32 = 0x24B6;
pub(super) const CIRCLED_LOWER_BASE: u32 = 0x24D0;
pub(super) const CIRCLED_JAMO_BASE: u32 = 0x3260;
pub(super) const CIRCLED_SYLLABLE_BASE: u32 = 0x326E;
const HANGUL_DIGITS: &str = "영일이삼사오육칠팔구";
const IDEOGRAPH_DIGITS: &str = "零一二三四五六七八九";
const MAX_LETTER_REPEAT: u32 = 26;
const MAX_CIRCLED: u32 = 20;

/// Writes `number` in `format`, or in Arabic digits when the format has no sign for it.
pub(super) fn format_number(format: NumberFormat, number: u32) -> String {
    let text = match format {
        NumberFormat::Digit => None,
        NumberFormat::CircledDigit => circled(CIRCLED_DIGIT_BASE, number, MAX_CIRCLED),
        NumberFormat::UpperRoman => roman(number).map(|text| text.to_uppercase()),
        NumberFormat::LowerRoman => roman(number),
        NumberFormat::UpperLatin => letters(number).map(|text| text.to_uppercase()),
        NumberFormat::LowerLatin => letters(number),
        NumberFormat::CircledUpperLatin => circled(CIRCLED_UPPER_BASE, number, 26),
        NumberFormat::CircledLowerLatin => circled(CIRCLED_LOWER_BASE, number, 26),
        NumberFormat::HangulSyllable => cycle(&GANADA, number).map(String::from),
        NumberFormat::CircledHangulSyllable => circled(CIRCLED_SYLLABLE_BASE, number, 14),
        NumberFormat::HangulJamo => cycle(&CHOSUNG, number).map(String::from),
        NumberFormat::CircledHangulJamo => circled(CIRCLED_JAMO_BASE, number, 14),
        NumberFormat::HangulNumeral => numeral(HANGUL_DIGITS, "십", number),
        NumberFormat::Ideograph => numeral(IDEOGRAPH_DIGITS, "十", number),
        NumberFormat::CircledIdeograph => circled(0x3280, number, 10),
    };
    text.unwrap_or_else(|| number.to_string())
}

/// Writes the label of a paragraph from a level's format, where `^1` to `^9` stand for the
/// numbers of the levels from the top, `^n` for the path of numbers down to this level, and `^N`
/// for that path with a period after it.
pub(super) fn label(
    format: &str,
    formats: &[NumberFormat],
    numbers: &[u32],
    level: usize,
) -> String {
    let mut out = String::new();
    let mut characters = format.chars();
    while let Some(character) = characters.next() {
        if character != '^' {
            out.push(character);
            continue;
        }
        match characters.next() {
            Some(digit @ '1'..='9') => {
                let at = usize::try_from(u32::from(digit) - u32::from('1')).unwrap_or(0);
                out.push_str(&number_at(formats, numbers, at));
            }
            Some(':') => out.push_str(&number_at(formats, numbers, 9)),
            Some('n') => out.push_str(&path(formats, numbers, level)),
            Some('N') => {
                out.push_str(&path(formats, numbers, level));
                out.push('.');
            }
            Some(other) => {
                out.push('^');
                out.push(other);
            }
            None => out.push('^'),
        }
        if out.chars().count() > MAX_LABEL_CHARS {
            return numbers
                .get(level)
                .map_or_else(String::new, |number| number.to_string());
        }
    }
    out
}

fn number_at(formats: &[NumberFormat], numbers: &[u32], at: usize) -> String {
    let number = numbers.get(at).copied().unwrap_or(0);
    format_number(formats.get(at).copied().unwrap_or_default(), number)
}

fn path(formats: &[NumberFormat], numbers: &[u32], level: usize) -> String {
    (0..=level)
        .map(|at| number_at(formats, numbers, at))
        .collect::<Vec<_>>()
        .join(".")
}

fn cycle(table: &[char], number: u32) -> Option<char> {
    let offset = usize::try_from(number.checked_sub(1)?).ok()?;
    table.get(offset.checked_rem(table.len())?).copied()
}

fn circled(first: u32, number: u32, count: u32) -> Option<String> {
    if !(1..=count).contains(&number) {
        return None;
    }
    char::from_u32(first.checked_add(number)?.checked_sub(1)?).map(String::from)
}

fn numeral(digits: &str, ten: &str, number: u32) -> Option<String> {
    let table: Vec<char> = digits.chars().collect();
    let digit = |value: u32| table.get(usize::try_from(value).ok()?).copied();
    match number {
        1..=9 => digit(number).map(String::from),
        10 => Some(ten.to_string()),
        11..=99 => {
            let tens = number.checked_div(10)?;
            let ones = number.checked_rem(10)?;
            let mut text = String::new();
            if tens > 1 {
                text.push(digit(tens)?);
            }
            text.push_str(ten);
            if ones > 0 {
                text.push(digit(ones)?);
            }
            Some(text)
        }
        _ => None,
    }
}

fn repeated(table: &str, number: u32) -> Option<String> {
    let table: Vec<char> = table.chars().collect();
    let size = u32::try_from(table.len()).ok()?;
    let offset = number.checked_sub(1)?;
    let repeat = offset.checked_div(size)?.saturating_add(1);
    if repeat > MAX_LETTER_REPEAT {
        return None;
    }
    let letter = *table.get(usize::try_from(offset.checked_rem(size)?).ok()?)?;
    Some(std::iter::repeat_n(letter, usize::try_from(repeat).ok()?).collect())
}

fn letters(number: u32) -> Option<String> {
    repeated("abcdefghijklmnopqrstuvwxyz", number)
}

fn roman(number: u32) -> Option<String> {
    if !(1..=3999).contains(&number) {
        return None;
    }
    const TABLE: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut remaining = number;
    let mut text = String::new();
    for (value, symbol) in TABLE {
        while remaining >= value {
            text.push_str(symbol);
            remaining = remaining.saturating_sub(value);
        }
    }
    Some(text)
}

#[cfg(test)]
#[path = "numbers.test.rs"]
mod tests;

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
pub(super) const CIRCLED_IDEOGRAPH_BASE: u32 = 0x3280;
const CIRCLED_ZERO: u32 = 0x24EA;
const CIRCLED_21_BASE: u32 = 0x3251;
const CIRCLED_36_BASE: u32 = 0x32B1;

pub(super) fn circled_number(number: u32) -> Option<u32> {
    match number {
        0 => Some(CIRCLED_ZERO),
        1..=20 => Some(CIRCLED_DIGIT_BASE + number - 1),
        21..=35 => Some(CIRCLED_21_BASE + number - 21),
        36..=50 => Some(CIRCLED_36_BASE + number - 36),
        _ => None,
    }
}

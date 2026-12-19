const SECONDS_PER_DAY: f64 = 86_400.0;
const LAST_SERIAL: f64 = 2_958_466.0;
const LEAP_BUG_SERIAL: i64 = 60;
const MAC_OFFSET: i64 = 1_462;
const EPOCH_FROM_UNIX: i64 = -25_569;
const UNIX_FROM_ERA: i64 = 719_468;
const DAYS_PER_ERA: i64 = 146_097;
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MAX_SECTION: usize = 255;
const LITERALS: &str = "$-+/():!^&'~{}<>=,. ";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Year(usize),
    Month(usize),
    Minute(usize),
    Day(usize),
    Hour(usize),
    Second(usize),
    Noon { full: bool, lower: bool },
}

enum Token {
    Field(Part),
    Literal(String),
}

struct Moment {
    year: i64,
    month: usize,
    day: i64,
    weekday: usize,
    hour: i64,
    minute: i64,
    second: i64,
}

/// The text a date or time format section shows for a serial date, counted in days from the
/// start of 1900 or, for a workbook that counts from 1904, from that year, or `None` when the
/// section is not a date format this reader knows or the value is no date.
pub(super) fn date(value: f64, section: &str, from_1904: bool) -> Option<String> {
    let tokens = tokens(section)?;
    if !tokens.iter().any(|token| matches!(token, Token::Field(_))) {
        return None;
    }
    let moment = moment(value, from_1904)?;
    let twelve = tokens
        .iter()
        .any(|token| matches!(token, Token::Field(Part::Noon { .. })));
    let mut text = String::new();
    for token in &tokens {
        match token {
            Token::Literal(literal) => text.push_str(literal),
            Token::Field(part) => write_part(&mut text, *part, &moment, twelve),
        }
    }
    Some(text)
}

fn tokens(section: &str) -> Option<Vec<Token>> {
    if section.len() > MAX_SECTION {
        return None;
    }
    let characters: Vec<char> = section.chars().collect();
    let mut tokens: Vec<Token> = Vec::new();
    let mut at = 0;
    while let Some(&character) = characters.get(at) {
        crate::work::add(1);
        let lower = character.to_ascii_lowercase();
        if matches!(lower, 'y' | 'm' | 'd' | 'h' | 's') {
            let run = characters[at..]
                .iter()
                .take_while(|next| next.to_ascii_lowercase() == lower)
                .count();
            at += run;
            let part = match lower {
                'y' => Part::Year(run),
                'm' => Part::Month(run),
                'd' => Part::Day(run),
                'h' => Part::Hour(run),
                _ => Part::Second(run),
            };
            tokens.push(Token::Field(part));
            continue;
        }
        at += 1;
        match character {
            '"' => {
                let length = characters[at..].iter().position(|next| *next == '"')?;
                tokens.push(Token::Literal(characters[at..at + length].iter().collect()));
                at += length + 1;
            }
            '\\' => {
                tokens.push(Token::Literal(characters.get(at)?.to_string()));
                at += 1;
            }
            '_' => at += 1,
            '[' => {
                let length = characters[at..].iter().position(|next| *next == ']')?;
                let inside: String = characters[at..at + length].iter().collect();
                if !inside.starts_with('$') {
                    return None;
                }
                at += length + 1;
            }
            'A' | 'a' => {
                let lower = character == 'a';
                let rest: String = characters[at - 1..].iter().take(5).collect();
                let rest = rest.to_ascii_uppercase();
                if rest.starts_with("AM/PM") {
                    tokens.push(Token::Field(Part::Noon { full: true, lower }));
                    at += 4;
                } else if rest.starts_with("A/P") {
                    tokens.push(Token::Field(Part::Noon { full: false, lower }));
                    at += 2;
                } else {
                    return None;
                }
            }
            other if LITERALS.contains(other) || !other.is_ascii() => {
                tokens.push(Token::Literal(other.to_string()));
            }
            _ => return None,
        }
    }
    minutes(&mut tokens);
    Some(tokens)
}

fn minutes(tokens: &mut [Token]) {
    let fields: Vec<usize> = (0..tokens.len())
        .filter(|at| matches!(tokens[*at], Token::Field(_)))
        .collect();
    for (place, &at) in fields.iter().enumerate() {
        let Token::Field(Part::Month(run)) = tokens[at] else {
            continue;
        };
        let after_hour = place
            .checked_sub(1)
            .is_some_and(|before| matches!(tokens[fields[before]], Token::Field(Part::Hour(_))));
        let before_second = fields
            .get(place + 1)
            .is_some_and(|after| matches!(tokens[*after], Token::Field(Part::Second(_))));
        if run <= 2 && (after_hour || before_second) {
            tokens[at] = Token::Field(Part::Minute(run));
        }
    }
}

fn moment(value: f64, from_1904: bool) -> Option<Moment> {
    if !(0.0..LAST_SERIAL).contains(&value) {
        return None;
    }
    let mut seconds = (value * SECONDS_PER_DAY).round();
    let mut serial = (seconds / SECONDS_PER_DAY).floor();
    seconds -= serial * SECONDS_PER_DAY;
    if seconds >= SECONDS_PER_DAY {
        serial += 1.0;
        seconds -= SECONDS_PER_DAY;
    }
    if serial >= LAST_SERIAL {
        return None;
    }
    let serial = serial as i64;
    let seconds = seconds as i64;
    let (year, month, day, weekday_days) = if from_1904 {
        let days = serial + MAC_OFFSET;
        let (year, month, day) = civil(days);
        (year, month, day, days)
    } else if serial == LEAP_BUG_SERIAL {
        (1900, 2, 29, serial)
    } else if serial == 0 {
        (1900, 1, 0, serial)
    } else {
        let days = if serial < LEAP_BUG_SERIAL {
            serial + 1
        } else {
            serial
        };
        let (year, month, day) = civil(days);
        (year, month, day, serial)
    };
    Some(Moment {
        year,
        month,
        day,
        weekday: usize::try_from((weekday_days + 6).rem_euclid(7)).ok()?,
        hour: seconds / 3_600,
        minute: seconds / 60 % 60,
        second: seconds % 60,
    })
}

fn civil(days: i64) -> (i64, usize, i64) {
    let shifted = days + EPOCH_FROM_UNIX + UNIX_FROM_ERA;
    let era = shifted.div_euclid(DAYS_PER_ERA);
    let of_era = shifted.rem_euclid(DAYS_PER_ERA);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, usize::try_from(month).unwrap_or(1), day)
}

fn write_part(text: &mut String, part: Part, moment: &Moment, twelve: bool) {
    let padded = |text: &mut String, value: i64, run: usize| {
        if run >= 2 {
            text.push_str(&format!("{value:02}"));
        } else {
            text.push_str(&value.to_string());
        }
    };
    let month_name = MONTHS[moment.month - 1];
    match part {
        Part::Year(run) if run <= 2 => text.push_str(&format!("{:02}", moment.year % 100)),
        Part::Year(_) => text.push_str(&moment.year.to_string()),
        Part::Month(run) if run <= 2 => padded(text, i64::try_from(moment.month).unwrap_or(1), run),
        Part::Month(3) => text.push_str(&month_name[..3]),
        Part::Month(4) => text.push_str(month_name),
        Part::Month(_) => text.push_str(&month_name[..1]),
        Part::Minute(run) => padded(text, moment.minute, run),
        Part::Day(run) if run <= 2 => padded(text, moment.day, run),
        Part::Day(3) => text.push_str(&WEEKDAYS[moment.weekday][..3]),
        Part::Day(_) => text.push_str(WEEKDAYS[moment.weekday]),
        Part::Hour(run) => {
            let hour = if twelve {
                (moment.hour + 11) % 12 + 1
            } else {
                moment.hour
            };
            padded(text, hour, run);
        }
        Part::Second(run) => padded(text, moment.second, run),
        Part::Noon { full, lower } => {
            let morning = moment.hour < 12;
            let mark = match (full, morning) {
                (true, true) => "AM",
                (true, false) => "PM",
                (false, true) => "A",
                (false, false) => "P",
            };
            if lower {
                text.push_str(&mark.to_ascii_lowercase());
            } else {
                text.push_str(mark);
            }
        }
    }
}

#[cfg(test)]
#[path = "dates.test.rs"]
mod tests;

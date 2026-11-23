use time::macros::format_description;
use time::{Date, Time};

pub const PERCENT_PLACES: usize = 7;
pub const PPB_PER_PERCENT: i64 = 10_000_000;
pub const RATIO_PLACES: usize = 9;
pub const PPB_OF_ONE: i64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalError {
    NotDecimal,
    TooManyPlaces,
    TooLarge,
}

pub fn percent_ppb(text: &str) -> Result<i64, DecimalError> {
    scaled(text, PERCENT_PLACES)
}

pub fn ratio_ppb(text: &str) -> Result<i64, DecimalError> {
    scaled(text, RATIO_PLACES)
}

pub fn whole(text: &str) -> Result<i64, DecimalError> {
    scaled(text, 0)
}

pub fn scaled(text: &str, places: usize) -> Result<i64, DecimalError> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (integer, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if integer.is_empty() || !digits(integer) || !digits(fraction) || unsigned.ends_with('.') {
        return Err(DecimalError::NotDecimal);
    }
    let fraction = fraction.trim_end_matches('0');
    if fraction.len() > places {
        return Err(DecimalError::TooManyPlaces);
    }
    let padded = format!("{integer}{fraction:0<places$}");
    let magnitude: i64 = padded.parse().map_err(|_| DecimalError::TooLarge)?;
    Ok(if negative { -magnitude } else { magnitude })
}

pub fn span_seconds(text: &str) -> Option<u64> {
    let unit = text.chars().last()?;
    let digits = text.strip_suffix(unit)?;
    let scale = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3_600,
        _ => return None,
    };
    let whole: u64 = digits
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| digits.parse().ok())
        .flatten()?;
    whole.checked_mul(scale)
}

pub fn date_of(text: &str) -> Option<Date> {
    Date::parse(text, &format_description!("[year]-[month]-[day]")).ok()
}

pub fn time_of_day(text: &str) -> Option<Time> {
    let bytes = text.as_bytes();
    if bytes.len() != 8 || bytes[2] != b':' || bytes[5] != b':' {
        return None;
    }
    let field = |at: usize| -> Option<u8> {
        let pair = &text[at..at + 2];
        pair.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| pair.parse().ok())
            .flatten()
    };
    Time::from_hms(field(0)?, field(3)?, field(6)?).ok()
}

pub fn time_text(time: Time) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        time.hour(),
        time.minute(),
        time.second()
    )
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/decimal.rs"]
mod tests;

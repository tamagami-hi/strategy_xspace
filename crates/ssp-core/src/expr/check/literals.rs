use super::{Checker, Scalar};
use crate::expr::value::{Value, ValueType};

const PAISE_PER_RUPEE: i64 = 100;
const DECIMAL_PLACES: usize = 2;

pub(super) fn paise_of(text: &str) -> Option<i64> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if fraction.len() > DECIMAL_PLACES {
        return None;
    }
    let padded = format!("{fraction:0<DECIMAL_PLACES$}");
    let paise = whole
        .parse::<i64>()
        .ok()?
        .checked_mul(PAISE_PER_RUPEE)?
        .checked_add(padded.parse::<i64>().ok()?)?;
    Some(if negative { -paise } else { paise })
}

pub(super) fn negated(text: &str) -> String {
    match text.strip_prefix('-') {
        Some(positive) => positive.to_string(),
        None => format!("-{text}"),
    }
}

impl Checker<'_> {
    pub(super) fn number_literal(&mut self, text: &str, offset: usize) -> Option<Scalar> {
        let number = text.parse::<f64>().ok().filter(|known| known.is_finite());
        let Some(number) = number else {
            return self.refuse_type(offset, format!("{text} is not a number that can be held"));
        };
        let mut scalar = self.constant(Value::Number(number), ValueType::Number);
        scalar.literal = Some(text.to_string());
        Some(scalar)
    }
}

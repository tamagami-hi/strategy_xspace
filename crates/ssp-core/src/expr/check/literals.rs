use super::{Checker, Scalar};
use crate::expr::ast::Arith;
use crate::expr::value::{Value, ValueType};

const PAISE_PER_RUPEE: i64 = 100;
const DECIMAL_PLACES: usize = 2;
const QUOTIENT_PLACES: u32 = 18;
const TEN: i128 = 10;

#[derive(Debug, Clone)]
pub(super) enum Literal {
    Written(String),
    Worked(String),
    Inexact,
}

impl Literal {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Written(text) | Self::Worked(text) => Some(text),
            Self::Inexact => None,
        }
    }

    fn negated(&self) -> Self {
        match self {
            Self::Written(text) => Self::Written(negated(text)),
            Self::Worked(text) => Self::Worked(negated(text)),
            Self::Inexact => Self::Inexact,
        }
    }
}

impl Scalar {
    pub(super) fn written_text(&self) -> Option<&str> {
        match &self.literal {
            Some(Literal::Written(text)) => Some(text),
            _ => None,
        }
    }

    pub(super) fn negated_literal(&self) -> Option<Literal> {
        self.literal.as_ref().map(Literal::negated)
    }
}

#[derive(Debug, Clone, Copy)]
struct Decimal {
    mantissa: i128,
    scale: u32,
}

impl Decimal {
    fn parse(text: &str) -> Option<Self> {
        let (negative, digits) = match text.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, text),
        };
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let plain = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || !plain(whole) || !plain(fraction) {
            return None;
        }
        let mantissa = format!("{whole}{fraction}").parse::<i128>().ok()?;
        Some(Self {
            mantissa: if negative { -mantissa } else { mantissa },
            scale: u32::try_from(fraction.len()).ok()?,
        })
    }

    fn rescaled(self, scale: u32) -> Option<i128> {
        let factor = TEN.checked_pow(scale.checked_sub(self.scale)?)?;
        self.mantissa.checked_mul(factor)
    }

    fn plus(self, other: Self) -> Option<Self> {
        let scale = self.scale.max(other.scale);
        let mantissa = self.rescaled(scale)?.checked_add(other.rescaled(scale)?)?;
        Some(Self { mantissa, scale })
    }

    fn minus(self, other: Self) -> Option<Self> {
        let negative = Self {
            mantissa: other.mantissa.checked_neg()?,
            scale: other.scale,
        };
        self.plus(negative)
    }

    fn times(self, other: Self) -> Option<Self> {
        Some(Self {
            mantissa: self.mantissa.checked_mul(other.mantissa)?,
            scale: self.scale.checked_add(other.scale)?,
        })
    }

    fn over(self, other: Self) -> Option<Self> {
        let numerator = self.mantissa.checked_mul(TEN.checked_pow(other.scale)?)?;
        let denominator = other.mantissa.checked_mul(TEN.checked_pow(self.scale)?)?;
        (0..=QUOTIENT_PLACES).find_map(|places| {
            let scaled = numerator.checked_mul(TEN.checked_pow(places)?)?;
            let whole = scaled.checked_rem(denominator)? == 0;
            whole.then_some(Self {
                mantissa: scaled.checked_div(denominator)?,
                scale: places,
            })
        })
    }

    fn text(self) -> String {
        let sign = if self.mantissa < 0 { "-" } else { "" };
        let digits = self.mantissa.unsigned_abs().to_string();
        let places = self.scale as usize;
        let padded = format!("{digits:0>width$}", width = places + 1);
        let (whole, fraction) = padded.split_at(padded.len() - places);
        match fraction.trim_end_matches('0') {
            "" => format!("{sign}{whole}"),
            fraction => format!("{sign}{whole}.{fraction}"),
        }
    }
}

fn worked(op: Arith, left: &str, right: &str) -> Literal {
    let decimal =
        Decimal::parse(left)
            .zip(Decimal::parse(right))
            .and_then(|(left, right)| match op {
                Arith::Add => left.plus(right),
                Arith::Subtract => left.minus(right),
                Arith::Multiply => left.times(right),
                Arith::Divide => left.over(right),
            });
    decimal.map_or(Literal::Inexact, |decimal| Literal::Worked(decimal.text()))
}

pub(super) fn joined(op: Arith, first: &Scalar, second: &Scalar) -> Option<Literal> {
    let (left, right) = (first.literal.as_ref()?, second.literal.as_ref()?);
    Some(match left.text().zip(right.text()) {
        Some((left, right)) => worked(op, left, right),
        None => Literal::Inexact,
    })
}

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
        scalar.literal = Some(Literal::Written(text.to_string()));
        Some(scalar)
    }

    pub(super) fn worked_literal(&mut self, text: &str, offset: usize) -> Option<Scalar> {
        let mut scalar = self.number_literal(text, offset)?;
        scalar.literal = Some(Literal::Worked(text.to_string()));
        Some(scalar)
    }
}

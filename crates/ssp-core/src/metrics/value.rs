use crate::results::settings::iso_date;
use serde::{Deserialize, Serialize};
use time::Date;

pub const NANO_PER_PAISA: i128 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Whole(i64),
    Real(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Paise,
    Count,
    Ratio,
    Number,
    Days,
    Seconds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Needs {
    Capital,
    Benchmark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Metric {
    pub value: Option<Value>,
    pub n: u64,
    pub unit: Unit,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "iso_date::option"
    )]
    pub date: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<Episode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub censored: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Needs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measured<T> {
    pub value: Option<T>,
    pub n: u64,
    pub unit: Unit,
}

impl<T> Measured<T> {
    pub fn new(value: Option<T>, n: usize, unit: Unit) -> Self {
        Self {
            value,
            n: n as u64,
            unit,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Episode {
    #[serde(with = "iso_date::option")]
    pub start: Option<Date>,
    #[serde(with = "iso_date")]
    pub trough: Date,
    #[serde(with = "iso_date::option")]
    pub recovery: Option<Date>,
}

impl Metric {
    pub fn new(value: Option<Value>, n: usize, unit: Unit) -> Self {
        Self {
            value,
            n: n as u64,
            unit,
            date: None,
            episode: None,
            censored: None,
            ci: None,
            needs: None,
            seed: None,
            cause: None,
        }
    }

    pub fn real(value: Option<f64>, n: usize, unit: Unit) -> Self {
        Self::new(value.map(Value::Real), n, unit)
    }

    pub fn number(value: Option<f64>, n: usize) -> Self {
        Self::real(value, n, Unit::Number)
    }

    pub fn needs_capital(n: usize, unit: Unit) -> Self {
        let mut metric = Self::new(None, n, unit);
        metric.needs = Some(Needs::Capital);
        metric
    }

    pub fn needs_benchmark(n: usize, unit: Unit) -> Self {
        let mut metric = Self::new(None, n, unit);
        metric.needs = Some(Needs::Benchmark);
        metric
    }

    pub fn because(mut self, cause: Option<String>) -> Self {
        if self.value.is_none() {
            self.cause = cause;
        }
        self
    }

    pub fn paise(value: Option<i64>, n: usize) -> Self {
        Self::new(value.map(Value::Whole), n, Unit::Paise)
    }

    pub fn count(value: usize, n: usize) -> Self {
        Self::new(Some(Value::Whole(value as i64)), n, Unit::Count)
    }

    pub fn ratio(part: usize, whole: usize) -> Self {
        let value = (whole > 0).then(|| Value::Real(part as f64 / whole as f64));
        Self::new(value, whole, Unit::Ratio)
    }
}

pub fn sum<I: IntoIterator<Item = Option<i64>>>(values: I) -> Option<i64> {
    values
        .into_iter()
        .try_fold(0i64, |total, value| total.checked_add(value?))
}

pub fn nano_to_paise(nano: i128) -> f64 {
    nano as f64 / NANO_PER_PAISA as f64
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/value.rs"]
mod tests;

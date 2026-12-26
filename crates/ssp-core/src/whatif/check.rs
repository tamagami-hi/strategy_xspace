use crate::whatif::form::After;
use serde::Serialize;
use std::f64::consts::LN_2;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub after: After,
    pub on: &'static str,
    pub against: Option<&'static str>,
    pub what: &'static str,
    pub found: Option<f64>,
    pub needed: f64,
    pub days: usize,
    pub by_luck: Option<f64>,
    pub passed: bool,
}

impl Check {
    pub fn at_least(self, what: &'static str, found: Option<f64>, needed: f64) -> Self {
        Self {
            what,
            found,
            needed,
            passed: found.is_some_and(|found| found >= needed),
            ..self
        }
    }

    pub fn at_most(self, what: &'static str, found: Option<f64>, needed: f64) -> Self {
        Self {
            passed: found.is_some_and(|found| found <= needed),
            ..self.at_least(what, found, needed)
        }
    }
}

pub fn by_luck(won: usize, days: usize) -> Option<f64> {
    let lost = days.checked_sub(won).filter(|_| days > 0)?;
    let mut exactly = -(days as f64) * LN_2;
    let mut chance = 0.0;
    for losses in 0..=lost {
        chance += exactly.exp();
        exactly += ((days - losses) as f64 / (losses + 1) as f64).ln();
    }
    Some(chance)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/check.rs"]
mod tests;

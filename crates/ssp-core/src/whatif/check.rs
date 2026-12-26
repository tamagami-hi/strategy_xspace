use crate::whatif::form::After;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub after: After,
    pub on: &'static str,
    pub way: &'static str,
    pub what: &'static str,
    pub found: Option<f64>,
    pub range: Option<[f64; 2]>,
    pub needed: f64,
    pub days: usize,
    pub judges: bool,
    pub passed: bool,
}

impl Check {
    pub fn at_most(self, what: &'static str, found: Option<f64>) -> Self {
        Self {
            what,
            found,
            passed: found.is_some_and(|found| found <= self.needed),
            ..self
        }
    }

    pub fn within(self, what: &'static str, found: Option<f64>) -> Self {
        Self {
            what,
            found,
            passed: found.is_some_and(|found| found.abs() <= self.needed),
            ..self
        }
    }

    pub fn range_reaches(self, what: &'static str, found: Option<f64>) -> Self {
        let outside = |[low, high]: [f64; 2]| low > self.needed || high < -self.needed;
        Self {
            what,
            found,
            passed: found.is_some() && self.range.is_some_and(|range| !outside(range)),
            ..self
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/check.rs"]
mod tests;

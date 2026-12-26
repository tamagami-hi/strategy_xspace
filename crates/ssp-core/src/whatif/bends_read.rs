use crate::whatif::bends::BENDS_IN_ONE;
use crate::whatif::bends_made::Answer;
use crate::whatif::form::Group;
use crate::whatif::lock::sha256_hex;
use serde::Deserialize;
use std::collections::BTreeMap;

pub static NO_BENDS: Bends = Bends {
    numbers: BTreeMap::new(),
    sha256: None,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bends {
    numbers: BTreeMap<i32, i32>,
    sha256: Option<String>,
}

#[derive(Deserialize)]
struct Report {
    asked: Asked,
    years: Vec<Year>,
}

#[derive(Deserialize)]
struct Asked {
    answer: String,
}

#[derive(Deserialize)]
struct Year {
    year: i32,
    number: Option<f64>,
}

impl Bends {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let report: Report = serde_json::from_slice(bytes)
            .map_err(|error| format!("it holds no number of the bend: {error}"))?;
        let judged = Answer::Judged.name();
        if report.asked.answer != judged {
            let answer = report.asked.answer;
            return Err(format!("its answer is {answer} and not {judged}"));
        }
        let years = report.years.into_iter();
        let numbers = years.filter_map(|held| {
            let number = held.number?;
            Some((held.year, (number * BENDS_IN_ONE).round() as i32))
        });
        Ok(Self {
            numbers: numbers.collect(),
            sha256: Some(sha256_hex(bytes)),
        })
    }

    pub fn sha256(&self) -> Option<&str> {
        self.sha256.as_deref()
    }

    pub fn are_given(&self) -> bool {
        !self.numbers.is_empty()
    }

    pub(super) fn tried(&self) -> impl Iterator<Item = i32> {
        let mut tried: Vec<i32> = self.numbers.values().copied().collect();
        tried.sort_unstable();
        tried.dedup();
        tried.into_iter()
    }

    pub(super) fn of(&self, year: i32, group: Group) -> Option<i32> {
        let number = self.numbers.get(&year).copied();
        number.filter(|_| group.is_marked())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bends_read.rs"]
pub(crate) mod tests;

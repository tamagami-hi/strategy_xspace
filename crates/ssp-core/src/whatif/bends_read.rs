use crate::whatif::decay::NEAR;
use crate::whatif::form::Group;
use crate::whatif::growth::{AtPlaces, Grows, Growth, PLACES};
use crate::whatif::lock::sha256_hex;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub static NO_BENDS: Bends = Bends {
    years: BTreeMap::new(),
    further: BTreeMap::new(),
    sha256: None,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bends {
    years: BTreeMap<i32, [Grows; NEAR.len()]>,
    further: BTreeMap<i32, Grows>,
    sha256: Option<String>,
}

#[derive(Deserialize)]
struct Report {
    by_the_mean: Vec<Year>,
}

#[derive(Deserialize)]
struct Year {
    year: i32,
    usual: Option<Smile>,
}

#[derive(Deserialize)]
struct Smile {
    places: AtPlaces,
    gain: AtPlaces,
    level: [AtPlaces; NEAR.len()],
}

impl Bends {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let report: Report = serde_json::from_slice(bytes)
            .map_err(|error| format!("it holds no usual smile: {error}"))?;
        let mut years = BTreeMap::new();
        for held in report.by_the_mean {
            let Some(usual) = held.usual else {
                continue;
            };
            if usual.places != PLACES {
                return Err("its usual smile stands at other places".to_string());
            }
            let grows = usual.level.map(|level| {
                Grows::of(Growth {
                    level,
                    gain: usual.gain,
                })
            });
            years.insert(held.year, grows);
        }
        match years.is_empty() {
            true => Err("it holds no year with a usual smile".to_string()),
            false => Ok(Self {
                years,
                further: BTreeMap::new(),
                sha256: Some(sha256_hex(bytes)),
            }),
        }
    }

    pub fn further(years: impl Iterator<Item = (i32, Growth)>) -> Self {
        Self {
            years: BTreeMap::new(),
            further: years.map(|(year, held)| (year, Grows::of(held))).collect(),
            sha256: None,
        }
    }

    pub fn sha256(&self) -> Option<&str> {
        self.sha256.as_deref()
    }

    pub fn are_given(&self) -> bool {
        !self.years.is_empty()
    }

    pub fn growth(&self, year: i32, days_left: usize) -> Option<Growth> {
        let held = self.years.get(&year)?;
        held.get(days_left).map(|grows| grows.growth())
    }

    pub(super) fn tried(&self, group: Group) -> BTreeSet<Grows> {
        let years = self.years.keys().chain(self.further.keys());
        years.filter_map(|year| self.of(*year, group)).collect()
    }

    pub(super) fn of(&self, year: i32, group: Group) -> Option<Grows> {
        match group.days_left() {
            Some(left) => self.years.get(&year).map(|held| held[left]),
            None => self.further.get(&year).copied(),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bends_read.rs"]
pub(crate) mod tests;

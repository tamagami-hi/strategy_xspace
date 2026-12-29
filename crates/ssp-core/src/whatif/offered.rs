use crate::results::json::parse_json;
use crate::whatif::answered::Method;
use crate::whatif::days::Index;
use crate::whatif::given_seen::HoldsAt;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub const OFFERED_FILE: &str = "offered.json";
const TESTED_EVERY: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offered {
    pub underlying: String,
    pub method: Method,
    pub rule_sha256: String,
    pub days: usize,
    pub tested: Vec<usize>,
    pub shares: Vec<usize>,
    pub banks: Vec<usize>,
}

impl Offered {
    pub fn of(
        (index, method, rule_sha256): (Index, Method, &str),
        days: usize,
        holds: HoldsAt,
    ) -> Self {
        Self {
            underlying: index.name().to_string(),
            method,
            rule_sha256: rule_sha256.to_string(),
            days,
            tested: holds.tested,
            shares: holds.shares,
            banks: holds.banks,
        }
    }

    pub fn read(folder: &Path, index: Index, method: Method) -> Result<Option<Self>, String> {
        let path = folder.join(OFFERED_FILE);
        let named = |error: String| format!("{}: {error}", path.display());
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(named(error.to_string())),
        };
        let offered: Self = parse_json(&bytes).map_err(|error| named(error.to_string()))?;
        let is_its = offered.underlying == index.name() && offered.method == method;
        if !is_its {
            tracing::warn!("what if: the test of a share's move is of another method");
        }
        Ok(is_its.then_some(offered))
    }

    pub fn holds(&self, of_the_banks: bool, from: usize) -> bool {
        let held = if of_the_banks {
            &self.banks
        } else {
            &self.shares
        };
        let near = |a: usize, b: usize| a.abs_diff(b) <= TESTED_EVERY;
        let beside = |at: usize| {
            let others = self.tested.iter().copied();
            others.filter(move |other| *other != at && near(*other, at))
        };
        let reaches = |at: usize| {
            let mut to = beside(at);
            to.any(|to| held.contains(&to) && (at.min(to)..=at.max(to)).contains(&from))
        };
        let stands_alone = |at: usize| at == from && beside(at).next().is_none();
        held.iter().any(|at| reaches(*at) || stands_alone(*at))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/offered.rs"]
mod tests;

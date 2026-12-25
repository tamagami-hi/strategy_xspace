mod advance;
mod chain;
mod events;
pub mod market;
mod view;

use chain::Chain;
use serde_json::Value;
use ssp_core::results::fills::Side;
use ssp_core::spec::leg_rules::LegRules;
use std::collections::BTreeMap;

pub use market::{Asked, Point, RuleMarket, Walk};

#[derive(Debug, Clone, PartialEq)]
pub struct RuleSet {
    pub rules: LegRules,
    pub text: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub since: u64,
    pub set: Option<RuleSet>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Act {
    Exit {
        leg: u16,
        reason: crate::replay::book::ExitReason,
    },
    Enter {
        side: Side,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pending {
    root: u16,
    at: u64,
    act: Act,
    awaits_under: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Rules {
    versions: BTreeMap<u16, Vec<Version>>,
    chains: BTreeMap<u16, Chain>,
    pending: Vec<Pending>,
    through: Option<u64>,
    ids: BTreeMap<(u16, u32), u16>,
}

impl Rules {
    pub fn set(&mut self, leg: u16, since: u64, set: Option<RuleSet>) {
        let versions = self.versions.entry(leg).or_default();
        versions.retain(|version| version.since != since);
        let at = versions.partition_point(|version| version.since < since);
        versions.insert(at, Version { since, set });
    }

    pub fn forget(&mut self, leg: u16) {
        self.versions.remove(&leg);
        self.chains.remove(&leg);
        self.pending.retain(|pending| pending.root != leg);
    }

    pub fn clear_all(&mut self) {
        *self = Self::default();
    }

    pub fn in_force(&self, leg: u16, second: u64) -> Option<&RuleSet> {
        let versions = self.versions.get(&leg)?;
        let held = versions
            .iter()
            .rev()
            .find(|version| version.since <= second)?;
        held.set.as_ref()
    }

    pub(crate) fn judging(&self, leg: u16, second: u64) -> Option<(usize, &RuleSet)> {
        let versions = self.versions.get(&leg)?;
        let (index, version) = versions
            .iter()
            .enumerate()
            .rev()
            .find(|(_, version)| version.since < second)?;
        version.set.as_ref().map(|set| (index, set))
    }

    pub fn has_rules(&self) -> bool {
        !self.versions.is_empty()
    }

    pub fn ahead_of(&self, second: u64) -> bool {
        self.through.is_some_and(|through| through > second)
    }

    pub fn reset(&mut self) {
        self.chains.clear();
        self.pending.clear();
        self.through = None;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/rules.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/rules_unpriced.rs"]
mod unpriced_tests;

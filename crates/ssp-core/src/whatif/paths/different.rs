use crate::whatif::paths::RunDrawn;
use std::collections::BTreeMap;

fn different(days: &[u32]) -> f64 {
    let mut taken: BTreeMap<u32, u64> = BTreeMap::new();
    for day in days {
        *taken.entry(*day).or_default() += 1;
    }
    let pairs = |count: u64| (count * count.saturating_sub(1)) as f64;
    let share = taken.into_values().map(pairs).sum::<f64>();
    pairs(days.len() as u64) / share
}

impl RunDrawn {
    pub fn different_days(&self) -> f64 {
        different(&self.taken)
    }

    pub fn different_smile_days(&self) -> f64 {
        different(&self.smiles)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/whatif/paths_different.rs"]
mod tests;

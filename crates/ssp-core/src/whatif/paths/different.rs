use crate::whatif::paths::RunDrawn;
use std::collections::BTreeMap;

impl RunDrawn {
    pub fn different_days(&self) -> f64 {
        let mut taken: BTreeMap<u32, u64> = BTreeMap::new();
        for day in &self.taken {
            *taken.entry(*day).or_default() += 1;
        }
        let pairs = |count: u64| (count * count.saturating_sub(1)) as f64;
        let share = taken.into_values().map(pairs).sum::<f64>();
        pairs(self.taken.len() as u64) / share
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/whatif/paths_different.rs"]
mod tests;

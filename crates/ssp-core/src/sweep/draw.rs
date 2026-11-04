use super::error::SweepError;
use super::grid::{Combination, Declared, chosen, combinations};
use super::seeded::SplitMix64;
use std::collections::BTreeSet;

pub fn random_draw<T: Clone + PartialEq>(
    declared: &[Declared<T>],
    samples: usize,
    seed: u64,
    most: usize,
) -> Result<Vec<Combination<T>>, SweepError> {
    let found = combinations(declared)?;
    if samples == 0 {
        return Err(SweepError::NoSamples);
    }
    if samples > most {
        return Err(SweepError::TooMany {
            found: samples as u128,
            limit: most,
        });
    }
    if samples as u128 > found {
        return Err(SweepError::SamplesAboveGrid {
            samples,
            combinations: found,
        });
    }
    let mut seeded = SplitMix64::new(seed);
    let mut seen = BTreeSet::new();
    let mut drawn = Vec::with_capacity(samples);
    while drawn.len() < samples {
        let picks: Vec<usize> = declared
            .iter()
            .map(|one| seeded.below(one.values.len() as u64) as usize)
            .collect();
        if !seen.contains(&picks) {
            drawn.push(chosen(declared, &picks));
            seen.insert(picks);
        }
    }
    Ok(drawn)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sweep/draw.rs"]
mod tests;

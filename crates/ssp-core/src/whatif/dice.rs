use crate::sweep::seeded::SplitMix64;

const TRIES: usize = 1_000;
const WIDENED: i32 = 6;
const TWICE_AS_WIDE: f64 = 4.0;
const PARTS: f64 = (1_u64 << 53) as f64;
const LEFT_OUT: u32 = 11;

#[derive(Debug, Clone, PartialEq)]
pub struct Weights {
    shares: Vec<f64>,
    summed: Vec<f64>,
}

impl Weights {
    pub fn of(weights: &[f64]) -> Option<Self> {
        let largest = weights.iter().copied().fold(0.0, f64::max);
        let mut sum = 0.0;
        let summed = weights.iter().map(|weight| {
            sum += weight;
            sum
        });
        (largest > 0.0).then(|| Self {
            summed: summed.collect(),
            shares: weights.iter().map(|weight| weight / largest).collect(),
        })
    }

    pub fn shares(&self) -> &[f64] {
        &self.shares
    }

    fn by_their_sum(&self, share: f64) -> usize {
        let total = self.summed.last().copied().unwrap_or_default();
        let wanted = share * total;
        let drawn = self.summed.partition_point(|sum| *sum <= wanted);
        let last = self.summed.partition_point(|sum| *sum < total);
        drawn.min(last)
    }
}

fn stream(seed: u64, path: u32, run: usize) -> SplitMix64 {
    let mixed = |of: u64| SplitMix64::new(of).next_u64();
    SplitMix64::new(mixed(mixed(seed) ^ u64::from(path)) ^ run as u64)
}

fn share(dice: &mut SplitMix64) -> f64 {
    (dice.next_u64() >> LEFT_OUT) as f64 / PARTS
}

pub fn day_of(seed: u64, path: u32, run: usize, weights: &Weights) -> usize {
    let mut dice = stream(seed, path, run);
    for _ in 0..TRIES {
        let day = dice.below(weights.shares.len() as u64) as usize;
        if share(&mut dice) < weights.shares[day] {
            return day;
        }
    }
    weights.by_their_sum(share(&mut dice))
}

pub fn like_day_of(
    (seed, path, run): (u64, u32, usize),
    weights: &Weights,
    apart: impl Fn(usize) -> f64,
) -> usize {
    let mut dice = stream(seed, path, run);
    for wider in (0..WIDENED).map(|times| TWICE_AS_WIDE.powi(times)) {
        for _ in 0..TRIES {
            let day = dice.below(weights.shares.len() as u64) as usize;
            let (drawn, most) = (share(&mut dice), weights.shares[day]);
            if drawn < most && drawn < most * (-apart(day) / wider / 2.0).exp() {
                return day;
            }
        }
    }
    weights.by_their_sum(share(&mut dice))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/dice.rs"]
mod tests;

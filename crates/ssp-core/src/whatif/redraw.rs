use crate::sweep::seeded::SplitMix64;

pub const SEED: u64 = 0x5E34_2026_1226;
const OUTSIDE_A_SIDE: usize = 20;

pub fn drawn(days: usize, redraws: usize, seed: u64, mut each: impl FnMut(&[u32])) {
    if days == 0 {
        return;
    }
    let mut dice = SplitMix64::new(seed);
    let mut counts = vec![0; days];
    for _ in 0..redraws {
        counts.fill(0);
        for _ in 0..days {
            counts[dice.below(days as u64) as usize] += 1;
        }
        each(&counts);
    }
}

pub fn share_above_zero(gains: &[f64], redraws: usize, seed: u64) -> Option<f64> {
    if gains.is_empty() || redraws == 0 {
        return None;
    }
    let mut above = 0_usize;
    drawn(gains.len(), redraws, seed, |counts| {
        let gained = counts.iter().zip(gains);
        let total: f64 = gained.map(|(count, gain)| f64::from(*count) * gain).sum();
        above += usize::from(total > 0.0);
    });
    Some(above as f64 / redraws as f64)
}

pub fn middle_90(mut values: Vec<f64>) -> Option<[f64; 2]> {
    values.sort_by(f64::total_cmp);
    let cut = values.len() / OUTSIDE_A_SIDE;
    let low = values.get(cut)?;
    let high = values.get(values.len() - 1 - cut)?;
    Some([*low, *high])
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/redraw.rs"]
mod tests;

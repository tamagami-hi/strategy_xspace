use crate::metrics::stats::distribution::normal_cdf;
use crate::sweep::seeded::SplitMix64;

const TRIES: usize = 10_000;
const A_TIE: f64 = 1e-9;

pub fn chances(shares: &[f64]) -> Vec<f64> {
    let mut chances = vec![1.0];
    for share in shares {
        chances.push(0.0);
        for count in (0..chances.len()).rev() {
            let one_less = if count == 0 { 0.0 } else { chances[count - 1] };
            chances[count] = chances[count] * (1.0 - share) + one_less * share;
        }
    }
    chances
}

fn narrowest(chances: &[f64], level: f64) -> [usize; 2] {
    let (mut from, mut held) = (0, 0.0);
    let mut found: Option<(usize, f64, [usize; 2])> = None;
    for (to, chance) in chances.iter().enumerate() {
        held += chance;
        while from < to && held - chances[from] >= level {
            held -= chances[from];
            from += 1;
        }
        if held < level {
            continue;
        }
        let width = to - from;
        found = match found {
            Some((least, most, [low, high])) if width == least && (held - most).abs() <= A_TIE => {
                Some((least, most, [low.min(from), high.max(to)]))
            }
            Some((least, most, _)) if (width, -held) >= (least, -most) => found,
            _ => Some((width, held, [from, to])),
        };
    }
    found.map_or([0, chances.len() - 1], |(_, _, band)| band)
}

pub fn band(shares: &[f64], level: f64) -> [usize; 2] {
    narrowest(&chances(shares), level)
}

pub fn pairs(missed: &[bool]) -> usize {
    let two = missed.windows(2);
    two.filter(|two| two[0] && two[1]).count()
}

pub fn pairs_by_luck(missed: &[bool], level: f64, seed: u64) -> [usize; 2] {
    let (mut dice, mut order) = (SplitMix64::new(seed), missed.to_vec());
    let mut counts = vec![0.0; missed.len().max(1)];
    for _ in 0..TRIES {
        for at in (1..order.len()).rev() {
            order.swap(at, dice.below(at as u64 + 1) as usize);
        }
        counts[pairs(&order)] += 1.0 / TRIES as f64;
    }
    narrowest(&counts, level)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stands {
    pub under: usize,
    pub alike: usize,
    pub of: usize,
}

impl Stands {
    pub fn among(values: impl Iterator<Item = f64>, real: f64) -> Self {
        let mut stands = Self {
            under: 0,
            alike: 0,
            of: 0,
        };
        for value in values.filter(|value| !value.is_nan()) {
            stands.of += 1;
            stands.under += usize::from(value < real);
            stands.alike += usize::from(value == real);
        }
        stands
    }

    pub fn untied(self, dice: &mut SplitMix64) -> Self {
        let before = dice.below(self.alike as u64 + 1) as usize;
        Self {
            under: self.under + before,
            alike: 0,
            ..self
        }
    }

    fn place(self, one_in: usize) -> usize {
        (self.of / one_in).max(1)
    }

    pub fn is_below(self, one_in: usize) -> bool {
        self.under + self.alike < self.place(one_in)
    }

    pub fn is_above(self, one_in: usize) -> bool {
        self.of - self.under < self.place(one_in)
    }

    pub fn is_within(self, one_in: usize) -> bool {
        !self.is_below(one_in) && !self.is_above(one_in)
    }
}

pub fn miss(values: &mut [f64], real: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    let count = values.len() as f64;
    let away: f64 = values.iter().map(|value| (value - real).abs()).sum();
    let each = values.iter().enumerate();
    let apart: f64 = each
        .map(|(at, value)| (2.0 * at as f64 - count + 1.0) * value)
        .sum();
    away / count - apart / (count * (count - 1.0))
}

pub fn bell_miss(size: f64, real: f64) -> f64 {
    let at = real / size;
    let height = (-at * at / 2.0).exp() / std::f64::consts::TAU.sqrt();
    let flat = 1.0 / std::f64::consts::PI.sqrt();
    size * (at * (2.0 * normal_cdf(at) - 1.0) + 2.0 * height - flat)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/luck.rs"]
mod tests;

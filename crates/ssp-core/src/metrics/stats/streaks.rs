use super::distribution::normal_cdf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Streaks {
    pub wins: usize,
    pub losses: usize,
}

pub fn longest_streaks<T: Copy + Into<i128>>(outcomes: &[T]) -> Option<Streaks> {
    if outcomes.is_empty() {
        return None;
    }
    let (mut winning, mut losing) = (0usize, 0usize);
    let mut longest = Streaks { wins: 0, losses: 0 };
    for outcome in outcomes {
        let outcome: i128 = (*outcome).into();
        winning = if outcome > 0 { winning + 1 } else { 0 };
        losing = if outcome < 0 { losing + 1 } else { 0 };
        longest.wins = longest.wins.max(winning);
        longest.losses = longest.losses.max(losing);
    }
    Some(longest)
}

pub fn runs_test_p<T: Copy + Into<i128>>(outcomes: &[T]) -> Option<f64> {
    let signs: Vec<bool> = outcomes
        .iter()
        .map(|outcome| (*outcome).into())
        .filter(|outcome: &i128| *outcome != 0)
        .map(|outcome| outcome > 0)
        .collect();
    let wins = signs.iter().filter(|won| **won).count() as f64;
    let losses = signs.len() as f64 - wins;
    let size = signs.len() as f64;
    let runs = 1.0 + signs.windows(2).filter(|pair| pair[0] != pair[1]).count() as f64;
    let product = 2.0 * wins * losses;
    let variance = product * (product - size) / (size * size * (size - 1.0));
    if wins == 0.0 || losses == 0.0 || variance <= 0.0 {
        return None;
    }
    let z = (runs - (product / size + 1.0)) / variance.sqrt();
    Some(2.0 * normal_cdf(-z.abs()))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/streaks.rs"]
mod tests;

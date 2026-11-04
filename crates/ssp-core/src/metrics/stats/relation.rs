use super::moments::mean;

const MIN_SAMPLE: usize = 3;

struct Comoments {
    left_spread: f64,
    right_spread: f64,
    shared: f64,
}

pub fn correlation(left: &[f64], right: &[f64]) -> Option<f64> {
    let found = comoments(left, right)?;
    let scale = found.left_spread * found.right_spread;
    (scale > 0.0).then(|| found.shared / scale.sqrt())
}

pub fn beta(pnl: &[f64], benchmark: &[f64]) -> Option<f64> {
    let found = comoments(pnl, benchmark)?;
    (found.left_spread > 0.0 && found.right_spread > 0.0).then(|| found.shared / found.right_spread)
}

fn comoments(left: &[f64], right: &[f64]) -> Option<Comoments> {
    if left.len() != right.len() || left.len() < MIN_SAMPLE {
        return None;
    }
    let (left_mean, right_mean) = (mean(left)?, mean(right)?);
    let spread = |values: &[f64], centre: f64| -> f64 {
        values.iter().map(|value| (value - centre).powi(2)).sum()
    };
    let shared = left
        .iter()
        .zip(right)
        .map(|(one, other)| (one - left_mean) * (other - right_mean))
        .sum();
    Some(Comoments {
        left_spread: spread(left, left_mean),
        right_spread: spread(right, right_mean),
        shared,
    })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/relation.rs"]
mod tests;

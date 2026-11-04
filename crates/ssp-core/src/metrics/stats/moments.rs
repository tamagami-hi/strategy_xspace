const MIN_SKEW_SAMPLE: usize = 3;
const MIN_KURTOSIS_SAMPLE: usize = 4;

pub fn floats(pnl: &[i64]) -> Vec<f64> {
    pnl.iter().map(|value| *value as f64).collect()
}

pub fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

pub fn sample_sd(values: &[f64]) -> Option<f64> {
    if values.len() < 2 {
        return None;
    }
    let centre = mean(values)?;
    let squares: f64 = values.iter().map(|value| (value - centre).powi(2)).sum();
    Some((squares / (values.len() - 1) as f64).sqrt())
}

pub fn skew(values: &[f64]) -> Option<f64> {
    if values.len() < MIN_SKEW_SAMPLE {
        return None;
    }
    let spread = central_moment(values, 2)?;
    (spread > 0.0).then_some(central_moment(values, 3)? / spread.powf(1.5))
}

pub fn kurtosis(values: &[f64]) -> Option<f64> {
    if values.len() < MIN_KURTOSIS_SAMPLE {
        return None;
    }
    let spread = central_moment(values, 2)?;
    (spread > 0.0).then_some(central_moment(values, 4)? / (spread * spread))
}

pub fn excess_kurtosis(values: &[f64]) -> Option<f64> {
    kurtosis(values).map(|found| found - 3.0)
}

pub fn autocorrelation(values: &[f64], lag: usize) -> Option<f64> {
    if lag >= values.len() {
        return None;
    }
    let centre = mean(values)?;
    let deviations: Vec<f64> = values.iter().map(|value| value - centre).collect();
    let spread: f64 = deviations.iter().map(|value| value * value).sum();
    let lagged: f64 = deviations
        .iter()
        .zip(&deviations[lag..])
        .map(|(early, late)| early * late)
        .sum();
    (spread > 0.0).then_some(lagged / spread)
}

fn central_moment(values: &[f64], power: i32) -> Option<f64> {
    let centre = mean(values)?;
    let total: f64 = values
        .iter()
        .map(|value| (value - centre).powi(power))
        .sum();
    Some(total / values.len() as f64)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/moments.rs"]
mod tests;

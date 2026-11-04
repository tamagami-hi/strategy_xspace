const LEAST: f64 = 1.0;

fn ascending(p_values: &[f64]) -> Option<Vec<usize>> {
    let is_probability = |p: &f64| (0.0..=1.0).contains(p);
    if p_values.is_empty() || !p_values.iter().all(is_probability) {
        return None;
    }
    let mut order: Vec<usize> = (0..p_values.len()).collect();
    order.sort_by(|one, other| p_values[*one].total_cmp(&p_values[*other]));
    Some(order)
}

fn step_up(p_values: &[f64], scale: f64) -> Option<Vec<f64>> {
    let order = ascending(p_values)?;
    let mut adjusted = vec![LEAST; p_values.len()];
    let mut lowest = LEAST;
    for (place, at) in order.iter().enumerate().rev() {
        lowest = lowest.min(scale * p_values[*at] / (place + 1) as f64);
        adjusted[*at] = lowest;
    }
    Some(adjusted)
}

pub fn bonferroni(p_values: &[f64]) -> Option<Vec<f64>> {
    ascending(p_values)?;
    let scale = p_values.len() as f64;
    Some(p_values.iter().map(|p| (scale * p).min(LEAST)).collect())
}

pub fn holm(p_values: &[f64]) -> Option<Vec<f64>> {
    let order = ascending(p_values)?;
    let count = p_values.len();
    let mut adjusted = vec![LEAST; count];
    let mut highest = 0.0_f64;
    for (place, at) in order.iter().enumerate() {
        let scaled = (count - place) as f64 * p_values[*at];
        highest = highest.max(scaled.min(LEAST));
        adjusted[*at] = highest;
    }
    Some(adjusted)
}

pub fn benjamini_hochberg(p_values: &[f64]) -> Option<Vec<f64>> {
    step_up(p_values, p_values.len() as f64)
}

pub fn benjamini_yekutieli(p_values: &[f64]) -> Option<Vec<f64>> {
    let count = p_values.len();
    let harmonic: f64 = (1..=count).map(|place| 1.0 / place as f64).sum();
    step_up(p_values, count as f64 * harmonic)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/adjusted.rs"]
mod tests;

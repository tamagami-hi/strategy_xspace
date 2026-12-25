const FINE_FROM: i32 = -20;
const FINE_TO: i32 = 80;
const FINE: f64 = 0.05;
const COARSE: [f64; 8] = [1.0, 2.0, 4.0, 6.0, 9.0, 13.0, 18.0, 25.0];
const LEVEL_FINE: f64 = 0.2;
const LEVEL_OUTER: [f64; 4] = [1.0, 3.0, 7.0, 15.0];
const GROWTH_OUTER: [f64; 3] = [1.0, 3.0, 7.0];

#[derive(Debug, Clone, PartialEq)]
pub struct Numbers {
    pub start_every: u64,
    pub least_days: usize,
    pub redraws: usize,
    pub nodes: Vec<f64>,
    pub levels: Vec<f64>,
    pub growths: Vec<f64>,
}

impl Numbers {
    pub fn plan() -> Self {
        let fine = (FINE_FROM..=FINE_TO).map(|step| f64::from(step) * FINE);
        let levels = (-10..=20).map(|step| f64::from(step) * LEVEL_FINE);
        let growths = (-5..=10).map(|step| f64::from(step) * LEVEL_FINE);
        Self {
            start_every: 300,
            least_days: 140,
            redraws: 2_000,
            nodes: with_outer(fine.collect(), &COARSE),
            levels: with_outer(levels.collect(), &LEVEL_OUTER),
            growths: with_outer(growths.collect(), &GROWTH_OUTER),
        }
    }

    pub fn wider(&self) -> Self {
        Self {
            nodes: widened(&self.nodes),
            levels: widened(&self.levels),
            growths: widened(&self.growths),
            ..self.clone()
        }
    }
}

fn with_outer(inner: Vec<f64>, outer: &[f64]) -> Vec<f64> {
    let (Some(first), Some(last)) = (inner.first().copied(), inner.last().copied()) else {
        return inner;
    };
    let below = outer.iter().rev().map(|step| first - step);
    let above = outer.iter().map(|step| last + step);
    below.chain(inner.iter().copied()).chain(above).collect()
}

fn widened(values: &[f64]) -> Vec<f64> {
    let (Some(first), Some(last)) = (values.first(), values.last()) else {
        return Vec::new();
    };
    let span = last - first;
    with_outer(values.to_vec(), &[span / 4.0, span / 2.0, span])
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/numbers.rs"]
mod tests;

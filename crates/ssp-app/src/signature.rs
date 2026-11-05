pub const INTERVALS: [usize; 12] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DayPoint {
    pub returns: u64,
    pub realised_variance: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Total {
    pub days: u64,
    pub returns: u64,
    variance_sum: f64,
}

impl Total {
    pub fn with(self, point: Option<DayPoint>) -> Self {
        match point {
            None => self,
            Some(point) => Self {
                days: self.days + 1,
                returns: self.returns + point.returns,
                variance_sum: self.variance_sum + point.realised_variance,
            },
        }
    }

    pub fn mean(&self) -> Option<f64> {
        (self.days > 0).then(|| self.variance_sum / self.days as f64)
    }
}

pub fn unbroken_runs(samples: impl IntoIterator<Item = (u64, Option<i64>)>) -> Vec<Vec<i64>> {
    let mut runs: Vec<Vec<i64>> = Vec::new();
    let mut previous = None;
    for (second, spot) in samples {
        let Some(spot) = spot.filter(|spot| *spot > 0) else {
            previous = None;
            continue;
        };
        match runs.last_mut() {
            Some(run) if previous == Some(second.wrapping_sub(1)) => run.push(spot),
            _ => runs.push(vec![spot]),
        }
        previous = Some(second);
    }
    runs
}

pub fn day_signature(runs: &[Vec<i64>], intervals: &[usize]) -> Vec<Option<DayPoint>> {
    let (one_second_returns, _) = squared_returns(runs, 1);
    intervals
        .iter()
        .map(|interval| {
            let (returns, squares) = squared_returns(runs, *interval);
            (returns > 0).then(|| DayPoint {
                returns,
                realised_variance: squares * one_second_returns as f64
                    / (*interval as f64 * returns as f64),
            })
        })
        .collect()
}

fn squared_returns(runs: &[Vec<i64>], interval: usize) -> (u64, f64) {
    runs.iter()
        .flat_map(|run| run.iter().zip(run.iter().skip(interval)))
        .fold((0, 0.0), |(returns, squares), (from, to)| {
            let step = (*to as f64 / *from as f64).ln();
            (returns + 1, squares + step * step)
        })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/signature.rs"]
mod tests;

use std::iter::once;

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
    pub fn with(self, point: DayPoint) -> Self {
        Self {
            days: self.days + 1,
            returns: self.returns + point.returns,
            variance_sum: self.variance_sum + point.realised_variance,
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

pub fn day_signature(runs: &[Vec<i64>], intervals: &[usize]) -> Option<Vec<DayPoint>> {
    runs.iter().any(|run| run.len() > 1).then(|| {
        intervals
            .iter()
            .map(|interval| DayPoint {
                returns: runs.iter().map(|run| whole_returns(run, *interval)).sum(),
                realised_variance: runs.iter().map(|run| over_offsets(run, *interval)).sum(),
            })
            .collect()
    })
}

fn whole_returns(run: &[i64], interval: usize) -> u64 {
    run.len().saturating_sub(interval) as u64
}

fn over_offsets(run: &[i64], interval: usize) -> f64 {
    let offsets = 0..interval;
    let squares: f64 = offsets.map(|at| grid_squares(run, interval, at)).sum();
    squares / interval as f64
}

fn grid_squares(run: &[i64], interval: usize, offset: usize) -> f64 {
    let last = run.len() - 1;
    let inside = (offset..last).step_by(interval).filter(|cut| *cut > 0);
    let (_, squares) = inside
        .chain(once(last))
        .fold((run[0], 0.0), |(from, squares), cut| {
            let step = (run[cut] as f64 / from as f64).ln();
            (run[cut], squares + step * step)
        });
    squares
}

#[cfg(test)]
#[path = "../../../tests/unit/app/signature.rs"]
mod tests;

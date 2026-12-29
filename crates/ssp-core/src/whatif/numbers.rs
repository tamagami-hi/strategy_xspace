use std::ops::RangeInclusive;

const FINE_FROM: i32 = -20;
const FINE_TO: i32 = 80;
const FINE: f64 = 0.05;
const COARSE: [f64; 8] = [1.0, 2.0, 4.0, 6.0, 9.0, 13.0, 18.0, 25.0];
const COARSER: [f64; 18] = [
    -6.0, -2.5, -1.0, -0.5, 0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 6.0,
    10.0,
];
const DRIFTS: i32 = 15;
const LEVEL_FINE: f64 = 0.2;
const LEVEL_OUTER: [f64; 4] = [1.0, 3.0, 7.0, 15.0];
const GROWTH_OUTER: [f64; 3] = [1.0, 3.0, 7.0];
const FINEST_IN_A_FILLED_GAP: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Learns {
    FromTheYearsBefore,
    FromTheOtherYears,
    FromEveryYear,
}

impl Learns {
    pub fn lets(self, of_the_day: i32, year: i32) -> bool {
        match self {
            Self::FromTheYearsBefore => of_the_day < year,
            Self::FromTheOtherYears => of_the_day != year,
            Self::FromEveryYear => true,
        }
    }

    pub fn years(self, first: i32, last: i32) -> RangeInclusive<i32> {
        match self {
            Self::FromTheYearsBefore => first + 1..=last + 1,
            _ => first..=last,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Numbers {
    pub learns: Learns,
    pub start_every: u64,
    pub times_every: u64,
    pub least_days: usize,
    pub least_days_for_two: usize,
    pub least_days_to_remember: usize,
    pub redraws: usize,
    pub coarse: Vec<f64>,
    pub drifts: i32,
    pub finer: bool,
    pub finest: f64,
    pub filled_between: [f64; 2],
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
            learns: Learns::FromTheYearsBefore,
            start_every: 300,
            times_every: 900,
            least_days: 40,
            least_days_for_two: 100,
            least_days_to_remember: 250,
            redraws: 2_000,
            coarse: COARSER.to_vec(),
            drifts: DRIFTS,
            finer: false,
            finest: FINE,
            filled_between: [-8.0, 10.0],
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

    pub fn finer(&self, best: &[f64]) -> Option<Self> {
        let beside = |low, high| best.iter().any(|dial| *dial == low || *dial == high);
        self.with_more(self.finest, beside)
    }

    pub fn filled(&self) -> Option<Self> {
        let [from, to] = self.filled_between;
        let step = FINEST_IN_A_FILLED_GAP * self.finest;
        self.with_more(step, |low, high| low < to && high > from)
    }

    fn with_more(&self, each: f64, wanted: impl Fn(f64, f64) -> bool) -> Option<Self> {
        let mut nodes = self.nodes.clone();
        for pair in self.nodes.windows(2) {
            let (low, high) = (pair[0], pair[1]);
            let steps = ((high - low) / each).round() as u32;
            if steps > 1 && wanted(low, high) {
                nodes.extend((1..steps).map(|step| low + f64::from(step) * each));
            }
        }
        nodes.sort_by(f64::total_cmp);
        let finer = nodes.len() > self.nodes.len();
        finer.then(|| Self {
            nodes,
            ..self.clone()
        })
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

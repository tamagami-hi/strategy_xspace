use crate::whatif::cooling::{HOUR, Legs};
use crate::whatif::form::Way;
use crate::whatif::judging::Start;
use crate::whatif::luck::Stands;
use crate::whatif::mark::EDGE;
use crate::whatif::paths::RunDrawn;
use crate::whatif::smiles::Smiles;
use crate::whatif::then::Then;
use crate::whatif::ways::logs;
use time::Date;

pub const TIMINGS: [&str; 2] = ["in_the_same_half", "in_the_other_half"];
pub const JOINS: [&str; 2] = ["no_join_in_the_hour", "a_join_in_the_hour"];
const LEAST_PATHS: usize = EDGE;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cooled {
    pub paths: f64,
    pub sum: f64,
    pub squares: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AfterAShock {
    pub cooled: [[Cooled; JOINS.len()]; TIMINGS.len()],
    pub of_one_day: Cooled,
    pub real: Option<[Option<Stands>; TIMINGS.len()]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimingSeen {
    pub date: Date,
    pub days_left: usize,
    pub ways: [AfterAShock; Way::ALL.len()],
}

impl Cooled {
    pub fn with(self, other: Self) -> Self {
        Self {
            paths: self.paths + other.paths,
            sum: self.sum + other.sum,
            squares: self.squares + other.squares,
        }
    }

    pub fn mean(self) -> Option<f64> {
        (self.paths > 0.0).then(|| self.sum / self.paths)
    }

    pub fn spread(self) -> Option<f64> {
        let mean = self.mean()?;
        Some((self.squares / self.paths - mean * mean).max(0.0).sqrt())
    }

    fn of(value: f64) -> Self {
        Self {
            paths: 1.0,
            sum: value,
            squares: value * value,
        }
    }
}

pub fn half_of_the_largest(logs: &[f64], (from, to): (usize, usize)) -> usize {
    let moved = |at: &usize| (logs[at + 1] - logs[*at]).abs();
    let largest = (from..to).fold(from, |largest, at| {
        if moved(&at) > moved(&largest) {
            at
        } else {
            largest
        }
    });
    usize::from(2 * (largest - from) >= to - from)
}

struct Halves {
    index: Vec<usize>,
    smile: Vec<usize>,
    dates: [Vec<Date>; 2],
}

fn halves<D>(start: &Start<'_, D>, drawn: &RunDrawn) -> Halves {
    let (behind, run) = (start.behind, drawn.run);
    let of = |then: &Then| half_of_the_largest(behind.walk(then).logs(), (run.from, run.to));
    let date = |then: &Then| behind.walk(then).date;
    let lenders = [behind.lenders(run), behind.whose_smile(run)];
    let [index, smile] = lenders.map(|days| days.iter().map(of).collect());
    Halves {
        index,
        smile,
        dates: lenders.map(|days| days.iter().map(date).collect()),
    }
}

pub fn timing_seen<D>(start: &Start<'_, D>, smiles: &Smiles) -> Option<TimingSeen> {
    let (legs, paths) = (Legs::of(start)?, start.paths);
    let halves: Vec<Halves> = paths
        .runs
        .iter()
        .map(|drawn| halves(start, drawn))
        .collect();
    let real = legs.on_the_real_day(smiles);
    let spots = paths.spots();
    let each: Vec<Vec<f64>> = (0..paths.count).map(|path| logs(&spots, path)).collect();
    let ways = Way::ALL.map(|way| {
        let mut cooled = [[Cooled::default(); JOINS.len()]; TIMINGS.len()];
        let mut of_one_day = Cooled::default();
        let mut alike: [Vec<f64>; TIMINGS.len()] = Default::default();
        for (path, logs) in each.iter().enumerate() {
            let Some((turn, value)) = legs.on_a_path((paths, path), logs, way) else {
                continue;
            };
            let at = paths.from + turn;
            let holds = |drawn: &RunDrawn| drawn.run.from <= at && at < drawn.run.to;
            let Some(run) = paths.runs.iter().position(holds) else {
                continue;
            };
            let drawn = &paths.runs[run];
            let [index, smile] = [&drawn.taken, &drawn.smiles].map(|days| days[path] as usize);
            if halves[run].dates[0][index] == halves[run].dates[1][smile] {
                of_one_day = of_one_day.with(Cooled::of(value));
                continue;
            }
            let timing = usize::from(halves[run].index[index] != halves[run].smile[smile]);
            let crosses = usize::from(drawn.run.to < at + HOUR);
            cooled[timing][crosses] = cooled[timing][crosses].with(Cooled::of(value));
            alike[timing].push(value);
        }
        let stands = |real: f64| {
            alike.each_ref().map(|alike| {
                let stands = || Stands::among(alike.iter().copied(), real);
                (alike.len() >= LEAST_PATHS).then(stands)
            })
        };
        let real = real[usize::from(way == Way::Rise)];
        AfterAShock {
            cooled,
            of_one_day,
            real: real.map(stands),
        }
    });
    Some(TimingSeen {
        date: start.known.date(),
        days_left: start.known.day().days_left,
        ways,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/shock_timing.rs"]
mod tests;

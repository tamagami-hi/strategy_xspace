use crate::whatif::bends::{BENDS_IN_ONE, BendsOfDay, NO_BEND, tried};
use crate::whatif::bent::{Bending, Bent};
use crate::whatif::cut::{Cut, Point, bend_in_heights};
use crate::whatif::decay::NEAR;
use crate::whatif::growth::PLACES;
use crate::whatif::numbers::Numbers;
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::usual::{NearDay, Usual, gains, usual};

pub(super) const NO_BEND_LATER: &str = "mean_no_bend_read_by_both_smiles";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Gaps {
    pairs: u32,
    sums: Vec<f64>,
}

impl Gaps {
    pub(super) fn add(&mut self, then: &Cut, now: &Cut) -> Result<(), &'static str> {
        let bending = Bending::of(then, now.moment.tau).ok_or(NO_BEND)?;
        let read_by_both = |point: &&Point| then.at(place(point, now, then.height)).is_some();
        let real: Vec<Point> = now.points.iter().filter(read_by_both).copied().collect();
        let later = bend_in_heights(&real).ok_or(NO_BEND_LATER)?;
        let gap = |number: f64| {
            let bent = bending.by(number);
            if bent.height() <= 0.0 {
                return Some(f64::INFINITY);
            }
            let points = real.iter().map(|point| foretold(&bent, then, now, point));
            let points: Option<Vec<Point>> = points.collect();
            Some(bend_in_heights(&points?)? - later)
        };
        let gaps: Option<Vec<f64>> = tried(false).into_iter().map(gap).collect();
        let gaps = gaps.ok_or(NO_BEND_LATER)?;
        self.sums.resize(gaps.len(), 0.0);
        for (sum, gap) in self.sums.iter_mut().zip(gaps) {
            *sum += gap;
        }
        self.pairs += 1;
        Ok(())
    }

    fn of_the_day(&self) -> Option<Vec<f64>> {
        let pairs = f64::from(self.pairs);
        (self.pairs > 0).then(|| self.sums.iter().map(|sum| sum / pairs).collect())
    }
}

fn place(point: &Point, of: &Cut, height: f64) -> f64 {
    point.x / of.height * height
}

fn drawn_on(cut: &Cut, x: f64) -> Option<f64> {
    let (last, before) = match (x < 0.0, &cut.points[..]) {
        (true, [last, before, ..]) | (false, [.., before, last]) => (last, before),
        _ => return None,
    };
    let along = (x - last.x) / (last.x - before.x);
    Some(last.sigma + along * (last.sigma - before.sigma))
}

fn foretold(bent: &Bent, then: &Cut, now: &Cut, point: &Point) -> Option<Point> {
    let height = bent.height();
    let x = place(point, now, height);
    let sigma = bent.of(x, then.at(x).or_else(|| drawn_on(then, x))?);
    Some(Point {
        sigma: sigma / height * now.height,
        ..*point
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ByTheMean {
    pub number: f64,
    pub range: Option<[f64; 2]>,
    pub days: usize,
    pub inside: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearsMean {
    pub year: i32,
    pub both: ByTheMean,
    pub by_days_left: Vec<(usize, ByTheMean)>,
    pub usual: Option<Usual>,
    pub gains_apart: [[Option<f64>; PLACES.len()]; NEAR.len()],
}

fn made(days: &[&BendsOfDay], numbers: &Numbers, seed: u64) -> Option<ByTheMean> {
    let held: Vec<Vec<f64>> = days
        .iter()
        .filter_map(|day| day.gaps.of_the_day())
        .collect();
    if held.len() < numbers.least_days {
        return None;
    }
    let nothing = |count: &dyn Fn(usize) -> f64| {
        let mut sums = vec![0.0; tried(false).len()];
        let counted = held.iter().enumerate().map(|(at, gaps)| (count(at), gaps));
        for (count, gaps) in counted.filter(|(count, _)| *count > 0.0) {
            for (sum, gap) in sums.iter_mut().zip(gaps) {
                *sum += count * gap;
            }
        }
        where_nothing_is_missed(&sums)
    };
    let mut found = Vec::with_capacity(numbers.redraws);
    drawn(held.len(), numbers.redraws, SEED ^ seed, |counts| {
        found.push(nothing(&|at| f64::from(counts[at])).0);
    });
    let (number, inside) = nothing(&|_| 1.0);
    Some(ByTheMean {
        number,
        range: middle_90(found),
        days: held.len(),
        inside,
    })
}

fn where_nothing_is_missed(sums: &[f64]) -> (f64, bool) {
    let tried = tried(false);
    let above = sums.partition_point(|sum| *sum < 0.0);
    let (number, inside) = match above {
        0 => (tried[0], false),
        at if at == sums.len() || sums[at].is_infinite() => (tried[at - 1], false),
        at => {
            let part = sums[at - 1] / (sums[at - 1] - sums[at]);
            let between = tried[at - 1] + part * (tried[at] - tried[at - 1]);
            (between, true)
        }
    };
    ((number * BENDS_IN_ONE).round() / BENDS_IN_ONE, inside)
}

pub fn by_the_mean(days: &[BendsOfDay], numbers: &Numbers) -> Vec<YearsMean> {
    let years = days.iter().map(|day| day.date.year());
    let span = years.clone().min().zip(years.max()).into_iter();
    let after = span.flat_map(|(first, last)| first + 1..=last + 1);
    let of = |year: i32| {
        let before: Vec<&BendsOfDay> = days.iter().filter(|day| day.date.year() < year).collect();
        let seed = |at: usize| (year as u64) << 16 | 0xE0 | at as u64;
        let apart = NEAR.into_iter().filter_map(|left| {
            let near = before.iter().filter(|day| day.days_left == left);
            let near: Vec<&BendsOfDay> = near.copied().collect();
            Some((left, made(&near, numbers, seed(1 + left))?))
        });
        let both = made(&before, numbers, seed(0))?;
        let smiles = before.iter().map(|day| (day.days_left, &day.smiles));
        let smiles: Vec<NearDay<'_>> = smiles.collect();
        let near = NEAR.map(|left| {
            let near = smiles.iter().filter(|(days_left, _)| *days_left == left);
            gains(&near.copied().collect::<Vec<NearDay<'_>>>())
        });
        Some(YearsMean {
            year,
            by_days_left: apart.collect(),
            usual: usual(&smiles, numbers.redraws, seed(1 + NEAR.len())),
            gains_apart: near,
            both,
        })
    };
    after.filter_map(of).collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bends_mean.rs"]
mod tests;

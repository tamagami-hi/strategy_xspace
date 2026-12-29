use crate::whatif::alone::{Candidate, DRIFTS_APART, Needed, Step, Tried, place, places};
use crate::whatif::bends_read::Bends;
use crate::whatif::cells::{add_missed, makes_a_dial};
use crate::whatif::form::{After, Group, Key, Shape, Way};
use crate::whatif::growth::Grows;
use crate::whatif::judge::{Contract, Judged, Missed};
use crate::whatif::make::Ranges;
use crate::whatif::numbers::Numbers;
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::rules::{Alone, TIMES};
use crate::whatif::threads::spread;
use std::collections::BTreeMap;
use time::Date;

const USUAL_DAYS_A_YEAR: f64 = 250.0;
const HOUR: f64 = 3600.0;

#[derive(Debug, Clone, PartialEq)]
pub struct DayTimes {
    pub date: Date,
    cells: BTreeMap<Key, TimesCell>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct TimesCell {
    errors: Vec<f32>,
    height: f64,
    hour: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MadeTime {
    pub step: Step,
    pub time_range: Option<[f64; 2]>,
    pub time_inside: bool,
    pub drift_range: Option<[f64; 2]>,
    pub drift_inside: bool,
    pub points_an_hour: f64,
    pub days: usize,
}

impl MadeTime {
    pub fn alone(&self) -> Alone {
        self.step.alone()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Times {
    pub year: i32,
    made: Vec<Option<MadeTime>>,
}

impl Times {
    pub fn at(&self, after: After, group: Group) -> Option<MadeTime> {
        self.made[place(after, group)]
    }

    #[cfg(test)]
    pub(crate) fn alike(year: i32, (time, drift): (usize, i32)) -> Self {
        let made = MadeTime {
            step: Step {
                time,
                drift,
                bend: None,
            },
            time_range: None,
            time_inside: step_is_inside(time),
            drift_range: None,
            drift_inside: true,
            points_an_hour: 0.0,
            days: 1,
        };
        Self {
            year,
            made: vec![Some(made); places().count()],
        }
    }

    #[cfg(test)]
    pub(crate) fn put(&mut self, after: After, group: Group, step: Step) {
        let made = &mut self.made[place(after, group)];
        *made = made.map(|made| MadeTime { step, ..made });
    }
}

#[derive(Default)]
struct Gathered {
    tried: Vec<(Shape, Alone)>,
    options: u32,
    errors: Vec<f64>,
    pairs: u32,
    height: f64,
    hour: f64,
}

impl Gathered {
    fn mean(self) -> TimesCell {
        let (options, pairs) = (f64::from(self.options), f64::from(self.pairs));
        let errors = self.errors.iter().map(|sum| (sum / options) as f32);
        TimesCell {
            errors: errors.collect(),
            height: self.height / pairs,
            hour: self.hour / pairs,
        }
    }
}

pub fn day_times(day: &Judged, numbers: &Numbers, tried: &Tried) -> DayTimes {
    let answers = &numbers.coarse;
    let mut gathered: BTreeMap<Key, Gathered> = BTreeMap::new();
    day.each_pair(numbers.times_every, &mut Missed::new(), |pair| {
        let held = pair.contracts.iter().filter(|held| makes_a_dial(held));
        let held: Vec<&Contract> = held.collect();
        let end = pair.key.after.end(pair.start, day.hours.close);
        let Some(end) = end.filter(|_| pair.makes && !held.is_empty()) else {
            return;
        };
        let of = gathered.entry(pair.key).or_default();
        if of.pairs == 0 {
            of.tried = tried.alone(pair.key);
            of.errors = vec![0.0; of.tried.len() * answers.len()];
        }
        of.pairs += 1;
        of.height += pair.ahead.height();
        of.hour += pair.ahead.passed() * HOUR / (end - pair.start) as f64;
        for contract in held {
            of.options += 1;
            for (sums, tried) in of.errors.chunks_mut(answers.len()).zip(&of.tried) {
                add_missed(sums, contract, *tried, answers);
            }
        }
    });
    let means = gathered.into_iter().map(|(key, of)| (key, of.mean()));
    DayTimes {
        date: day.day.date,
        cells: means.collect(),
    }
}

#[derive(Clone, Copy)]
enum Before {
    Nothing,
    Drift(MadeTime),
    Both(MadeTime),
}

impl Before {
    fn lets(&self, step: Step) -> bool {
        match self {
            Self::Nothing => true,
            Self::Drift(made) => step.drift == made.step.drift,
            Self::Both(made) => {
                let apart = (step.drift - made.step.drift).abs();
                step.time == made.step.time && apart < DRIFTS_APART
            }
        }
    }
}

pub struct Making<'a> {
    pub numbers: &'a Numbers,
    pub bends: &'a Bends,
    pub tried: &'a Tried,
    pub ranges: Ranges,
    pub threads: usize,
}

impl Making<'_> {
    fn every_year(&self, days: &[DayTimes]) -> Vec<Times> {
        let years = days.iter().map(|day| day.date.year());
        let first = years.clone().min();
        let span = first.zip(years.max()).into_iter();
        let after = span.flat_map(|(first, last)| self.numbers.learns.years(first, last));
        after.map(|year| self.drifts(days, year)).collect()
    }

    pub fn drifts(&self, days: &[DayTimes], year: i32) -> Times {
        self.times(days, year, |_, _| Before::Nothing)
    }

    pub fn with(&self, days: &[DayTimes], first: &Times) -> Times {
        self.times(days, first.year, |after, group| {
            first
                .at(after, group)
                .map_or(Before::Nothing, Before::Drift)
        })
    }

    pub fn closer(&self, days: &[DayTimes], second: &Times) -> Times {
        self.times(days, second.year, |after, group| {
            second
                .at(after, group)
                .map_or(Before::Nothing, Before::Both)
        })
    }

    fn times(
        &self,
        days: &[DayTimes],
        year: i32,
        before_it: impl Fn(After, Group) -> Before + Sync,
    ) -> Times {
        let known = |day: &&DayTimes| self.numbers.learns.lets(day.date.year(), year);
        let before: Vec<&DayTimes> = days.iter().filter(known).collect();
        let wanted: Vec<(After, Group)> = places().collect();
        let made = spread(self.threads, &wanted, |(after, group)| {
            let held: Vec<DayRows<'_>> = before
                .iter()
                .map(|day| day.rows(*after, *group))
                .filter(|rows| rows.iter().any(Option::is_some))
                .collect();
            if held.len() < self.numbers.least_days {
                return None;
            }
            let seed = SEED ^ ((year as u64) << 16 | place(*after, *group) as u64);
            let sums = Sums::new(self.numbers, self.tried.at(*after, *group));
            let asked = (self.bends.of(year, *group), before_it(*after, *group));
            self.made(&held, sums, asked, seed)
        });
        Times { year, made }
    }

    fn made(
        &self,
        held: &[DayRows<'_>],
        mut sums: Sums<'_>,
        (bend, before): (Option<Grows>, Before),
        seed: u64,
    ) -> Option<MadeTime> {
        for rows in held {
            sums.add(rows, 1.0);
        }
        let asked = |held: &Candidate| held.step.bend == bend && before.lets(held.step);
        let Candidate { step, shape } = sums.best(asked)?;
        let redraws = match (self.ranges, &before) {
            (Ranges::None, _) | (_, Before::Both(_)) => 0,
            (Ranges::Drawn, _) => self.numbers.redraws,
        };
        let mut found = Vec::with_capacity(redraws);
        drawn(held.len(), redraws, seed, |counts| {
            sums.clear();
            for (rows, count) in held.iter().zip(counts).filter(|(_, count)| **count > 0) {
                sums.add(rows, f64::from(*count));
            }
            let best = sums.best(|held| asked(held) && held.shape == shape);
            found.extend(best.map(|best| best.step.alone()));
        });
        let range = |part: fn(&Alone) -> f64| middle_90(found.iter().map(part).collect());
        Some(MadeTime {
            step,
            time_range: match before {
                Before::Both(second) => second.time_range,
                _ => range(|alone| alone.time),
            },
            time_inside: bend.is_some() || step_is_inside(step.time),
            drift_range: match before {
                Before::Nothing => range(|alone| alone.drift),
                Before::Drift(made) | Before::Both(made) => made.drift_range,
            },
            drift_inside: step.drift.abs() < self.numbers.drifts * DRIFTS_APART,
            points_an_hour: points_an_hour(held, step.alone()),
            days: held.len(),
        })
    }
}

pub fn made_in_passes(
    (numbers, bends, threads): (&Numbers, &Bends, usize),
    drifts: &Tried,
    mut read: impl FnMut(&Tried) -> Vec<DayTimes>,
) -> Vec<Times> {
    let making = |tried| Making {
        numbers,
        bends,
        tried,
        ranges: Ranges::Drawn,
        threads,
    };
    let first = making(drifts).every_year(&read(drifts));
    let tried = Tried::times(&Needed::by(&first));
    let held = read(&tried);
    let with = |first: &Times| making(&tried).with(&held, first);
    let second: Vec<Times> = first.iter().map(with).collect();
    if !numbers.finer {
        return second;
    }
    let tried = Tried::closer(&Needed::by(&second), numbers);
    let held = read(&tried);
    let closer = |second: &Times| making(&tried).closer(&held, second);
    second.iter().map(closer).collect()
}

fn step_is_inside(time: usize) -> bool {
    (1..TIMES.len() - 1).contains(&time)
}

type DayRows<'a> = [Option<&'a TimesCell>; Way::ALL.len()];

impl DayTimes {
    fn rows(&self, after: After, group: Group) -> DayRows<'_> {
        Way::ALL.map(|way| {
            let key = Key { after, group, way };
            self.cells.get(&key)
        })
    }
}

fn points_an_hour(held: &[DayRows<'_>], alone: Alone) -> f64 {
    let cells = held.iter().flatten().flatten();
    let of = |cell: &&TimesCell| cell.height * (alone.grown(cell.hour) - 1.0);
    let sum: f64 = cells.clone().map(of).sum();
    100.0 * USUAL_DAYS_A_YEAR.sqrt() * sum / cells.count() as f64
}

struct Sums<'a> {
    by_way: [Vec<f64>; Way::ALL.len()],
    answers: &'a [f64],
    tried: &'a [Candidate],
}

impl<'a> Sums<'a> {
    fn new(numbers: &'a Numbers, tried: &'a [Candidate]) -> Self {
        let held = tried.len() * numbers.coarse.len();
        Self {
            by_way: Way::ALL.map(|_| vec![0.0; held]),
            answers: &numbers.coarse,
            tried,
        }
    }

    fn clear(&mut self) {
        for sums in &mut self.by_way {
            sums.fill(0.0);
        }
    }

    fn add(&mut self, rows: &DayRows<'_>, count: f64) {
        for (sums, row) in self.by_way.iter_mut().zip(rows) {
            let errors = row.map_or(&[][..], |cell| &cell.errors);
            for (sum, value) in sums.iter_mut().zip(errors) {
                *sum += count * f64::from(*value);
            }
        }
    }

    fn least(&self, at: usize) -> f64 {
        let count = self.answers.len();
        let of = |sums: &Vec<f64>| lowest_between(self.answers, &sums[at * count..][..count]);
        self.by_way.iter().map(of).sum()
    }

    fn best(&self, wanted: impl Fn(&Candidate) -> bool) -> Option<Candidate> {
        let mut best: Option<(Candidate, f64)> = None;
        let held = self.tried.iter().enumerate();
        for (at, candidate) in held.filter(|(_, held)| wanted(held)) {
            let least = self.least(at);
            if best.is_none_or(|(_, so_far)| least < so_far) {
                best = Some((*candidate, least));
            }
        }
        best.map(|(candidate, _)| candidate)
    }
}

fn lowest_between(answers: &[f64], sums: &[f64]) -> f64 {
    let lowest = (0..sums.len()).min_by(|a, b| sums[*a].total_cmp(&sums[*b]));
    let Some(at) = lowest else {
        return f64::INFINITY;
    };
    let beside = at.checked_sub(1).filter(|_| at + 1 < sums.len());
    let Some(before) = beside else {
        return sums[at];
    };
    let (left, right) = (answers[at] - answers[before], answers[at + 1] - answers[at]);
    let falls = (sums[at] - sums[before]) / left;
    let rises = (sums[at + 1] - sums[at]) / right;
    let bend = (rises - falls) / (left + right);
    let slope = falls + bend * left;
    match bend > 0.0 {
        true => sums[at] - slope * slope / (4.0 * bend),
        false => sums[at],
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/times.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/times_bent.rs"]
mod bent_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/times_closer.rs"]
mod closer_tests;

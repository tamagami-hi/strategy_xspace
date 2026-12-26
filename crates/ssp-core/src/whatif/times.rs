use crate::whatif::cells::{makes_a_dial, priced};
use crate::whatif::form::{After, Group, Key, Shape, Way};
use crate::whatif::judge::{Contract, Judged, Missed};
use crate::whatif::make::Ranges;
use crate::whatif::numbers::Numbers;
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::rules::{Rule, TIMES};
use crate::whatif::threads::spread;
use std::collections::BTreeMap;
use time::Date;

const PLACES: usize = After::ALL.len() * Group::ALL.len();

#[derive(Debug, Clone, PartialEq)]
pub struct DayTimes {
    pub date: Date,
    cells: BTreeMap<Key, Vec<f32>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MadeTime {
    pub step: usize,
    pub range: Option<[f64; 2]>,
    pub days: usize,
}

impl MadeTime {
    pub fn value(&self) -> f64 {
        TIMES[self.step]
    }

    pub fn as_a_simple_rule(&self) -> Option<&'static str> {
        match self.step {
            0 => Some("m"),
            step if step + 1 == TIMES.len() => Some("k"),
            _ => None,
        }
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
    pub(crate) fn alike(year: i32, step: usize) -> Self {
        let made = MadeTime {
            step,
            range: None,
            days: 1,
        };
        Self {
            year,
            made: vec![Some(made); PLACES],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Needed(Vec<Vec<usize>>);

impl Needed {
    pub fn by(years: &[Times]) -> Self {
        let of = |place: usize| {
            let made = years.iter().filter_map(|times| times.made[place]);
            let mut steps: Vec<usize> = made.map(|made| made.step).collect();
            steps.sort_unstable();
            steps.dedup();
            steps
        };
        Self((0..PLACES).map(of).collect())
    }

    pub fn at(&self, key: Key) -> &[usize] {
        &self.0[place(key.after, key.group)]
    }
}

fn place(after: After, group: Group) -> usize {
    after as usize * Group::ALL.len() + group as usize
}

fn tried(numbers: &Numbers) -> impl Iterator<Item = Rule> + '_ {
    TIMES.into_iter().flat_map(move |time| {
        Shape::ALL.into_iter().flat_map(move |shape| {
            let answers = numbers.coarse.iter();
            answers.map(move |answer| shape.timed(time, *answer))
        })
    })
}

pub fn day_times(day: &Judged, numbers: &Numbers) -> DayTimes {
    let rules: Vec<Rule> = tried(numbers).collect();
    let mut gathered: BTreeMap<Key, (u32, Vec<f64>)> = BTreeMap::new();
    day.each_pair(numbers.times_every, &mut Missed::new(), |pair| {
        let makes = |contract: &&Contract| pair.makes && makes_a_dial(contract);
        for contract in pair.contracts.iter().filter(makes) {
            let (options, sums) = gathered
                .entry(pair.key)
                .or_insert_with(|| (0, vec![0.0; rules.len()]));
            *options += 1;
            for (sum, rule) in sums.iter_mut().zip(&rules) {
                *sum += (priced(&pair.ahead, contract, *rule) - contract.real).abs();
            }
        }
    });
    let mean = |(key, (options, sums)): (Key, (u32, Vec<f64>))| {
        let means = sums.iter().map(|sum| (sum / f64::from(options)) as f32);
        (key, means.collect())
    };
    DayTimes {
        date: day.day.date,
        cells: gathered.into_iter().map(mean).collect(),
    }
}

pub fn make_times(
    days: &[DayTimes],
    year: i32,
    numbers: &Numbers,
    ranges: Ranges,
    threads: usize,
) -> Times {
    let before: Vec<&DayTimes> = days.iter().filter(|day| day.date.year() < year).collect();
    let wanted: Vec<(After, Group)> = After::ALL
        .into_iter()
        .flat_map(|after| Group::ALL.into_iter().map(move |group| (after, group)))
        .collect();
    let made = spread(threads, &wanted, |(after, group)| {
        let held: Vec<DayRows<'_>> = before
            .iter()
            .map(|day| {
                Way::ALL.map(|way| {
                    let key = Key {
                        after: *after,
                        group: *group,
                        way,
                    };
                    day.cells.get(&key).map(Vec::as_slice)
                })
            })
            .filter(|rows| rows.iter().any(Option::is_some))
            .collect();
        let redraws = match ranges {
            Ranges::Drawn => numbers.redraws,
            Ranges::None => 0,
        };
        let seed = SEED ^ ((year as u64) << 16 | place(*after, *group) as u64);
        (held.len() >= numbers.least_days).then(|| made(&held, numbers, redraws, seed))
    });
    Times { year, made }
}

type DayRows<'a> = [Option<&'a [f32]>; Way::ALL.len()];

struct Sums<'a> {
    by_way: [Vec<f64>; Way::ALL.len()],
    answers: &'a [f64],
}

impl<'a> Sums<'a> {
    fn new(numbers: &'a Numbers) -> Self {
        let answers = &numbers.coarse[..];
        let held = TIMES.len() * Shape::ALL.len() * answers.len();
        Self {
            by_way: Way::ALL.map(|_| vec![0.0; held]),
            answers,
        }
    }

    fn clear(&mut self) {
        for sums in &mut self.by_way {
            sums.fill(0.0);
        }
    }

    fn add(&mut self, rows: &DayRows<'_>, count: f64) {
        for (sums, row) in self.by_way.iter_mut().zip(rows) {
            for (sum, value) in sums.iter_mut().zip(row.unwrap_or_default()) {
                *sum += count * f64::from(*value);
            }
        }
    }

    fn least(&self, step: usize, shape: usize) -> f64 {
        let count = self.answers.len();
        let from = (step * Shape::ALL.len() + shape) * count;
        let of = |sums: &Vec<f64>| lowest_between(self.answers, &sums[from..from + count]);
        self.by_way.iter().map(of).sum()
    }

    fn best(&self, shapes: &[usize]) -> (usize, usize) {
        let mut best = (0, shapes[0], f64::INFINITY);
        for step in 0..TIMES.len() {
            for shape in shapes {
                let least = self.least(step, *shape);
                if least < best.2 {
                    best = (step, *shape, least);
                }
            }
        }
        (best.0, best.1)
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

fn made(held: &[DayRows<'_>], numbers: &Numbers, redraws: usize, seed: u64) -> MadeTime {
    let mut sums = Sums::new(numbers);
    for rows in held {
        sums.add(rows, 1.0);
    }
    let shapes: Vec<usize> = (0..Shape::ALL.len()).collect();
    let (step, shape) = sums.best(&shapes);
    let mut found = Vec::with_capacity(redraws);
    drawn(held.len(), redraws, seed, |counts| {
        sums.clear();
        for (rows, count) in held.iter().zip(counts).filter(|(_, count)| **count > 0) {
            sums.add(rows, f64::from(*count));
        }
        found.push(TIMES[sums.best(&[shape]).0]);
    });
    MadeTime {
        step,
        range: middle_90(found),
        days: held.len(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/times.rs"]
pub(crate) mod tests;

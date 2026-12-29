use crate::whatif::cells::{Cell, DayCells};
use crate::whatif::errors::Dialled;
use crate::whatif::form::{Dial, Form, Group, Key, Kind, Shape};
use crate::whatif::memory::Memory;
use crate::whatif::numbers::Numbers;
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::rules::Alone;
use crate::whatif::threads::spread;
use crate::whatif::times::{MadeTime, Times};
use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub time: MadeTime,
    pub dial: Dial,
    pub ranges: Vec<[f64; 2]>,
    pub days: usize,
    pub from: Group,
    pub inside: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearRule {
    pub year: i32,
    made: Vec<Option<Made>>,
}

impl Made {
    pub fn all_inside(&self) -> bool {
        self.inside && self.time.drift_inside
    }
}

impl YearRule {
    pub fn at(&self, form: Form, key: Key) -> Option<&Made> {
        self.made[place(form, key)].as_ref()
    }

    pub fn all_inside(&self) -> bool {
        self.made.iter().flatten().all(|made| made.inside)
    }

    pub fn is_empty(&self) -> bool {
        self.made.iter().all(Option::is_none)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Ruled<'a> {
    pub form: Form,
    pub rule: &'a YearRule,
}

impl Dialled for Ruled<'_> {
    fn shape(&self) -> Shape {
        self.form.shape
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        Some(self.rule.at(self.form, key)?.time.alone())
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        Some(self.rule.at(self.form, key)?.dial)
    }
}

fn place(form: Form, key: Key) -> usize {
    form.at() * Key::COUNT + key.at()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ranges {
    Drawn,
    None,
}

#[derive(Debug, Clone, Copy)]
pub struct Making<'a> {
    pub days: &'a [DayCells],
    pub times: &'a Times,
    pub numbers: &'a Numbers,
    pub ranges: Ranges,
    pub threads: usize,
}

impl Making<'_> {
    pub fn year(&self, memory: impl Fn(Form) -> Memory) -> YearRule {
        self.before(1, Form::all().map(|form| (form, memory(form))))
    }

    pub fn month(&self, month: u8, one: (Form, Memory)) -> YearRule {
        self.before(month, [one].into_iter())
    }

    fn before(&self, month: u8, forms: impl Iterator<Item = (Form, Memory)>) -> YearRule {
        let year = self.times.year;
        let known = |day: &&DayCells| {
            let of_the_day = day.date.year();
            let so_far = of_the_day == year && u8::from(day.date.month()) < month;
            so_far || self.numbers.learns.lets(of_the_day, year)
        };
        let days: Vec<&DayCells> = self.days.iter().filter(known).collect();
        let wanted: Vec<(Form, Memory, Key)> = forms
            .flat_map(|(form, memory)| Key::all().map(move |key| (form, memory, key)))
            .collect();
        let found = spread(self.threads, &wanted, |(form, memory, key)| {
            let by = By {
                days: &days,
                memory: *memory,
                making: self,
            };
            by.dial(*form, *key)
        });
        let mut made = vec![None; Form::COUNT * Key::COUNT];
        for ((form, _, key), found) in wanted.iter().zip(found) {
            made[place(*form, *key)] = found;
        }
        YearRule { year, made }
    }
}

struct By<'a> {
    days: &'a [&'a DayCells],
    memory: Memory,
    making: &'a Making<'a>,
}

pub(super) struct Found {
    pub(super) values: [f64; 2],
    pub(super) ranges: Vec<[f64; 2]>,
    pub(super) inside: bool,
}

struct Known<'a> {
    vix: f64,
    weight: f64,
    cell: &'a Cell,
}

impl By<'_> {
    fn dial(&self, form: Form, key: Key) -> Option<Made> {
        let one = Form {
            kind: Kind::One,
            ..form
        };
        key.group.neighbours().find_map(|group| {
            let key = Key { group, ..key };
            self.made_in(form, key).or_else(|| self.made_in(one, key))
        })
    }

    fn made_in(&self, form: Form, key: Key) -> Option<Made> {
        let numbers = self.making.numbers;
        let time = self.making.times.at(key.after, key.group)?;
        let since = (0..self.days.len()).rev();
        let held: Vec<Known<'_>> = self
            .days
            .iter()
            .zip(since)
            .filter_map(|(day, since)| {
                Some(Known {
                    vix: day.vix,
                    weight: self.memory.weight(since),
                    cell: day.at(key, time.step)?,
                })
            })
            .collect();
        if form.kind != Kind::One && held.len() < numbers.least_days_for_two {
            return None;
        }
        let shape = form.shape as usize;
        let curves = |held: &[&Known<'_>]| {
            let values: Vec<[f64; 2]> = numbers.nodes.iter().map(|dial| [*dial, 0.0]).collect();
            let rows: Vec<Weighed<'_>> = held
                .iter()
                .map(|day| (day.weight, &day.cell.curves[shape][..]))
                .collect();
            self.search(&rows, &values, (form, key))
        };
        let every: Vec<&Known<'_>> = held.iter().collect();
        let (dial, ranges, inside) = match form.kind {
            Kind::One => {
                let found = curves(&every)?;
                let dial = found.values[0];
                (Dial::One { dial }, vec![found.ranges], found.inside)
            }
            Kind::CalmAndNervous => {
                let vix_limit = median(held.iter().map(|day| day.vix).collect())?;
                let (calm, nervous): (Vec<_>, Vec<_>) =
                    every.iter().partition(|day| day.vix <= vix_limit);
                let (calm, nervous) = (curves(&calm)?, curves(&nervous)?);
                let dial = Dial::CalmAndNervous {
                    vix_limit,
                    calm: calm.values[0],
                    nervous: nervous.values[0],
                };
                let inside = calm.inside && nervous.inside;
                (dial, vec![calm.ranges, nervous.ranges], inside)
            }
            Kind::GrowsWithTheMove => {
                let values: Vec<[f64; 2]> = numbers
                    .levels
                    .iter()
                    .flat_map(|level| numbers.growths.iter().map(|growth| [*level, *growth]))
                    .collect();
                let rows: Vec<Weighed<'_>> = held
                    .iter()
                    .map(|day| (day.weight, &day.cell.grown[shape][..]))
                    .collect();
                let found = self.search(&rows, &values, (form, key))?;
                let [level, growth] = found.values;
                (
                    Dial::GrowsWithTheMove { level, growth },
                    vec![found.ranges],
                    found.inside,
                )
            }
        };
        let two = form.kind == Kind::GrowsWithTheMove;
        Some(Made {
            time,
            dial,
            ranges: ranges
                .into_iter()
                .flat_map(|ranges| ranges.into_iter().take(1 + usize::from(two)))
                .collect(),
            days: held.len(),
            from: key.group,
            inside,
        })
    }

    fn search(
        &self,
        rows: &[Weighed<'_>],
        values: &[[f64; 2]],
        (form, key): (Form, Key),
    ) -> Option<Found> {
        let Making { numbers, times, .. } = self.making;
        if rows.len() < numbers.least_days {
            return None;
        }
        let redraws = match self.making.ranges {
            Ranges::Drawn => numbers.redraws,
            Ranges::None => 0,
        };
        let seed = SEED ^ ((times.year as u64) << 16 | place(form, key) as u64);
        least(rows, values, redraws, seed)
    }
}

pub(super) type Weighed<'a> = (f64, &'a [f32]);

pub(super) fn least(
    rows: &[Weighed<'_>],
    values: &[[f64; 2]],
    redraws: usize,
    seed: u64,
) -> Option<Found> {
    let mut nearest: Vec<usize> = (0..values.len()).collect();
    nearest.sort_by(|a, b| {
        let size = |at: &usize| (values[*at][1].abs(), values[*at][0].abs());
        size(a).partial_cmp(&size(b)).unwrap_or(Ordering::Equal)
    });
    let best_of = |sums: &[f64]| {
        nearest
            .iter()
            .copied()
            .reduce(|best, at| match sums[at] < sums[best] {
                true => at,
                false => best,
            })
    };
    let mut sums = vec![0.0; values.len()];
    for (weight, row) in rows {
        add(&mut sums, row, *weight);
    }
    let best = values[best_of(&sums)?];
    let inside = (0..2).all(|part| {
        let parts = values.iter().map(|value| value[part]);
        let (low, high) = parts.fold((f64::MAX, f64::MIN), |(low, high), value| {
            (low.min(value), high.max(value))
        });
        low == high || (best[part] > low && best[part] < high)
    });
    let mut ranges = Vec::new();
    if redraws > 0 {
        let mut found: Vec<[f64; 2]> = Vec::with_capacity(redraws);
        drawn(rows.len(), redraws, seed, |counts| {
            sums.fill(0.0);
            let every = rows.iter().zip(counts);
            for ((weight, row), count) in every.filter(|(_, count)| **count > 0) {
                add(&mut sums, row, weight * f64::from(*count));
            }
            found.extend(best_of(&sums).map(|at| values[at]));
        });
        ranges = (0..2)
            .filter_map(|part| middle_90(found.iter().map(|value| value[part]).collect()))
            .collect();
    }
    Some(Found {
        values: best,
        ranges,
        inside,
    })
}

fn add(sums: &mut [f64], row: &[f32], count: f64) {
    for (sum, value) in sums.iter_mut().zip(row) {
        *sum += count * f64::from(*value);
    }
}

pub(super) fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    values.get(values.len().checked_sub(1)? / 2).copied()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/make.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/make_remembering.rs"]
mod remembering_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/make_from_few_days.rs"]
mod from_few_days_tests;

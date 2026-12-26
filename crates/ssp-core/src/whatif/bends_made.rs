use crate::whatif::bends::{BendsOfDay, Slice, tried};
use crate::whatif::make::{Weighed, least};
use crate::whatif::memory::Memory;
use crate::whatif::numbers::Numbers;
use crate::whatif::redraw::SEED;
use std::collections::BTreeMap;
use time::Date;

pub const ASKED_FOR: [i32; 3] = [2023, 2025, 2026];
pub const AT_LEAST: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Judged,
    Dropped,
    NotKnown,
}

impl Answer {
    pub fn name(self) -> &'static str {
        match self {
            Self::Judged => "judged",
            Self::Dropped => "dropped",
            Self::NotKnown => "not_known",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadeBend {
    pub number: f64,
    pub range: Option<[f64; 2]>,
    pub days: usize,
    pub inside: bool,
    pub missed_less_by: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearsBend {
    pub year: i32,
    pub memory: Memory,
    pub days_scored: usize,
    pub sums: Vec<(Memory, f64)>,
    pub with_each: Vec<(Memory, Option<f64>)>,
    pub slices: Vec<(Slice, MadeBend)>,
}

impl YearsBend {
    pub fn of(&self, slice: Slice) -> Option<&MadeBend> {
        let held = self.slices.iter().find(|(held, _)| *held == slice)?;
        Some(&held.1)
    }

    pub fn number(&self) -> Option<f64> {
        Some(self.of(Slice::Every)?.number)
    }
}

struct Rows {
    dates: Vec<Date>,
    since_first: Vec<usize>,
    errors: Vec<Vec<f32>>,
}

impl Rows {
    fn of(days: &[BendsOfDay], trading: &[Date], slice: Slice) -> Self {
        let held = days
            .iter()
            .filter_map(|day| Some((day.date, day.errors(slice)?)));
        let (dates, errors): (Vec<Date>, Vec<Vec<f32>>) = held.unzip();
        let place = |date: &Date| trading.partition_point(|held| held < date);
        Self {
            since_first: dates.iter().map(place).collect(),
            dates,
            errors,
        }
    }

    fn before(&self, year: i32) -> usize {
        self.dates.partition_point(|date| date.year() < year)
    }

    fn weighed(&self, year: i32, memory: Memory) -> Vec<Weighed<'_>> {
        let days = self.before(year);
        let last = self.since_first[..days].last().copied().unwrap_or(0);
        let held = self.since_first.iter().zip(&self.errors).take(days);
        held.map(|(at, errors)| (memory.weight(last - at), &errors[..]))
            .collect()
    }
}

struct Making<'a> {
    values: Vec<[f64; 2]>,
    numbers: &'a Numbers,
}

impl Making<'_> {
    fn at(&self, number: f64) -> usize {
        self.values
            .partition_point(|value| value[0] < number - 1e-9)
    }

    fn made(&self, rows: &[Weighed<'_>], redraws: usize, seed: u64) -> Option<MadeBend> {
        if rows.len() < self.numbers.least_days {
            return None;
        }
        let found = least(rows, &self.values, redraws, SEED ^ seed)?;
        let number = found.values[0];
        let missed = |at: usize| {
            let errors = rows.iter().map(|(weight, row)| weight * f64::from(row[at]));
            errors.sum::<f64>()
        };
        let as_today = missed(self.at(0.0));
        let less = 1.0 - missed(self.at(number)) / as_today;
        Some(MadeBend {
            number,
            range: found.ranges.first().copied(),
            days: rows.len(),
            inside: found.inside,
            missed_less_by: (as_today > 0.0).then_some(less),
        })
    }
}

pub fn made(days: &[BendsOfDay], trading: &[Date], numbers: &Numbers) -> Vec<YearsBend> {
    let years = days.iter().map(|day| day.date.year());
    let span = years.clone().min().zip(years.max());
    let making = Making {
        values: tried(numbers.finer)
            .into_iter()
            .map(|number| [number, 0.0])
            .collect(),
        numbers,
    };
    let slices: Vec<(Slice, Rows)> = Slice::ALL
        .into_iter()
        .map(|slice| (slice, Rows::of(days, trading, slice)))
        .collect();
    let every = &slices[0].1;
    let mut scored: BTreeMap<usize, f64> = BTreeMap::new();
    let mut days_scored = 0;
    let mut found = Vec::new();
    for year in span
        .into_iter()
        .flat_map(|(first, last)| first + 1..=last + 1)
    {
        let with_each: Vec<(Memory, Option<f64>)> = Memory::TRIED
            .into_iter()
            .map(|memory| {
                let made = making.made(&every.weighed(year, memory), 0, 0);
                (memory, made.map(|made| made.number))
            })
            .collect();
        let sums: Vec<(Memory, f64)> = scored
            .iter()
            .map(|(at, sum)| (Memory::TRIED[*at], *sum))
            .collect();
        let best = sums.iter().min_by(|(_, a), (_, b)| a.total_cmp(b));
        let best = best.filter(|_| days_scored >= numbers.least_days_to_remember);
        let memory = best.map_or(Memory::AllAlike, |(memory, _)| *memory);
        let of = |(at, (slice, rows)): (usize, &(Slice, Rows))| {
            let seed = (year as u64) << 16 | at as u64;
            let made = making.made(&rows.weighed(year, memory), numbers.redraws, seed)?;
            Some((*slice, made))
        };
        let made: Vec<(Slice, MadeBend)> = slices.iter().enumerate().filter_map(of).collect();
        if made.is_empty() {
            continue;
        }
        found.push(YearsBend {
            year,
            memory,
            days_scored,
            sums,
            with_each: with_each.clone(),
            slices: made,
        });
        let numbers: Option<Vec<f64>> = with_each.iter().map(|(_, number)| *number).collect();
        if let Some(numbers) = numbers {
            let own = every.before(year)..every.before(year + 1);
            days_scored += own.len();
            for (at, number) in numbers.into_iter().enumerate() {
                let errors = every.errors[own.clone()].iter();
                let sum = errors.map(|row| f64::from(row[making.at(number)]));
                *scored.entry(at).or_default() += sum.sum::<f64>();
            }
        }
    }
    found
}

pub fn answer(years: &[YearsBend]) -> Answer {
    let reaches = |slice: Slice| {
        let of = |year: i32| {
            let held = years.iter().find(|held| held.year == year)?;
            Some(held.of(slice)?.number >= AT_LEAST - 1e-9)
        };
        ASKED_FOR.map(of)
    };
    let none = [Some(false); ASKED_FOR.len()];
    match (reaches(Slice::Every), reaches(Slice::NoiseAllowed)) {
        (plain, _) if plain.contains(&Some(true)) => Answer::Judged,
        (plain, allowed) if plain == none && allowed == none => Answer::Dropped,
        _ => Answer::NotKnown,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bends_made.rs"]
mod tests;

use crate::whatif::choose::{Choice, choose, day_total};
use crate::whatif::errors::{DayErrors, SIMPLE};
use crate::whatif::form::{Form, Key, Kind, Shape};
use crate::whatif::limits::Limits;
use crate::whatif::make::{Ruled, YearRule};
use crate::whatif::marks::{Mark, Scope, marks};
use crate::whatif::memory::Memory;
use crate::whatif::numbers::Numbers;
use crate::whatif::redraw::{SEED, share_above_zero};
use std::collections::BTreeMap;
use time::Date;

pub const SHOWN: Form = Form {
    shape: Shape::Slope,
    kind: Kind::One,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialsOf {
    EveryDayAlike,
    EachYearsMemory,
}

impl DialsOf {
    pub fn name(self) -> &'static str {
        match self {
            Self::EveryDayAlike => "every_day_alike",
            Self::EachYearsMemory => "each_year_s_memory",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub dials: DialsOf,
    pub numbers: Numbers,
    pub years: Vec<YearRule>,
    pub errors: Vec<DayErrors>,
    pub choice: Option<Choice>,
    pub marks: Vec<Mark>,
}

impl Version {
    pub fn of(
        (dials, numbers): (DialsOf, Numbers),
        years: Vec<YearRule>,
        errors: Vec<DayErrors>,
        (limits, form): (Option<&Limits>, Option<Form>),
    ) -> Self {
        let choice = choose(&errors, numbers.redraws).map(|choice| Choice {
            form: form.unwrap_or(choice.form),
            ..choice
        });
        let judged = choice.as_ref().zip(limits);
        let marks = judged.map_or_else(Vec::new, |(choice, limits)| {
            let rule = SIMPLE + choice.form.at();
            marks(&errors, rule, (Scope::FreeDays, limits), numbers.redraws)
        });
        Self {
            dials,
            numbers,
            years,
            errors,
            choice,
            marks,
        }
    }

    pub fn for_year(&self, year: i32) -> Option<Ruled<'_>> {
        let form = self.choice.as_ref()?.form;
        let rule = self.years.iter().find(|rule| rule.year == year)?;
        Some(Ruled { form, rule })
    }

    pub(super) fn totals(&self) -> Vec<(Date, f64)> {
        let form = self.choice.as_ref().map(|choice| choice.form);
        let of = |day: &DayErrors| Some((day.date, day_total(day)?[SIMPLE + form?.at()]));
        self.errors.iter().filter_map(of).collect()
    }
}

fn by_the_year(memory: usize, form: Form) -> usize {
    SIMPLE + memory * Form::COUNT + form.at()
}

fn by_the_month(memory: usize) -> usize {
    SIMPLE + Memory::TRIED.len() * Form::COUNT + memory
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormsMemory {
    pub year: i32,
    pub form: Form,
    pub memory: Memory,
    pub days_scored: usize,
    pub sums: Vec<(Memory, f64)>,
}

pub fn memories(errors: &[DayErrors], years: &[i32], least: usize) -> Vec<FormsMemory> {
    let scored: Vec<(i32, Vec<f64>)> = errors
        .iter()
        .filter_map(|day| Some((day.date.year(), day_total(day)?)))
        .collect();
    let of = |year: i32, form: Form| {
        let before = scored.iter().filter(move |(scored, _)| *scored < year);
        let days_scored = before.clone().count();
        let sum = |memory| {
            let column = by_the_year(memory, form);
            before.clone().map(|(_, day)| day[column]).sum::<f64>()
        };
        let sums: Vec<(Memory, f64)> = Memory::TRIED
            .into_iter()
            .enumerate()
            .map(|(at, memory)| (memory, sum(at)))
            .collect();
        let least_sum = sums.iter().min_by(|(_, a), (_, b)| a.total_cmp(b));
        let chosen = least_sum.filter(|_| days_scored >= least);
        FormsMemory {
            year,
            form,
            memory: chosen.map_or(Memory::AllAlike, |(memory, _)| *memory),
            days_scored,
            sums,
        }
    };
    let years = years.iter();
    years
        .flat_map(|year| Form::all().map(move |form| of(*year, form)))
        .collect()
}

pub fn memory_of(memories: &[FormsMemory], year: i32, form: Form) -> Memory {
    let mut held = memories.iter();
    let held = held.find(|held| (held.year, held.form) == (year, form));
    held.map_or(Memory::AllAlike, |held| held.memory)
}

pub fn remembered(
    errors: &[DayErrors],
    alike: &[DayErrors],
    memories: &[FormsMemory],
) -> Vec<DayErrors> {
    let tried = |memory: Memory| Memory::TRIED.iter().position(|tried| *tried == memory);
    let of = |(day, alike): (&DayErrors, &DayErrors)| {
        let forms = Form::all().map(|form| {
            let memory = memory_of(memories, day.date.year(), form);
            by_the_year(tried(memory).unwrap_or(0), form)
        });
        let columns: Vec<usize> = (0..SIMPLE).chain(forms).collect();
        DayErrors {
            missed: alike.missed.clone(),
            ..day.of_rules(&columns)
        }
    };
    errors.iter().zip(alike).map(of).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gained {
    pub year: Option<i32>,
    pub days: usize,
    pub alike: f64,
    pub remembered: f64,
    pub better_in_redraws: Option<f64>,
}

pub fn gained(alike: &Version, remembered: &Version) -> Vec<Gained> {
    let pairs = alike.totals().into_iter().zip(remembered.totals());
    let pairs: Vec<(i32, f64, f64)> = pairs
        .map(|((date, a), (_, b))| (date.year(), a, b))
        .collect();
    let mut years: Vec<Option<i32>> = pairs.iter().map(|(year, ..)| Some(*year)).collect();
    years.dedup();
    let of = |asked: Option<i32>| {
        let held = pairs.iter();
        let held = held.filter(|(year, ..)| asked.is_none_or(|asked| *year == asked));
        let gains: Vec<f64> = held.clone().map(|(_, a, b)| a - b).collect();
        let seed = SEED ^ asked.map_or(0, |year| year as u64);
        Gained {
            year: asked,
            days: gains.len(),
            alike: held.clone().map(|(_, a, _)| a).sum(),
            remembered: held.map(|(.., b)| b).sum(),
            better_in_redraws: share_above_zero(&gains, alike.numbers.redraws, seed),
        }
    };
    let every = (!pairs.is_empty()).then_some(None);
    every.into_iter().chain(years).map(of).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub year: i32,
    pub key: Key,
    pub days: usize,
    pub simple: [f64; SIMPLE],
    pub by_the_year: [f64; Memory::TRIED.len()],
    pub by_the_month: [f64; Memory::TRIED.len()],
}

pub fn shown(errors: &[DayErrors]) -> Vec<Shown> {
    let mut held: BTreeMap<(i32, Key), (usize, Vec<f64>)> = BTreeMap::new();
    for day in errors {
        for key in Key::all() {
            let Some(means) = day.means(|row| row.key == key && row.is_judged()) else {
                continue;
            };
            let (days, sums) = held.entry((day.date.year(), key)).or_default();
            *days += 1;
            sums.resize(means.len(), 0.0);
            for (sum, mean) in sums.iter_mut().zip(means) {
                *sum += mean;
            }
        }
    }
    let row = |((year, key), (days, sums)): ((i32, Key), (usize, Vec<f64>))| {
        let mean = |column: usize| sums[column] / days as f64;
        Shown {
            year,
            key,
            days,
            simple: std::array::from_fn(mean),
            by_the_year: std::array::from_fn(|memory| mean(by_the_year(memory, SHOWN))),
            by_the_month: std::array::from_fn(|memory| mean(by_the_month(memory))),
        }
    };
    held.into_iter().map(row).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Remembering {
    pub memories: Vec<FormsMemory>,
    pub gained: Vec<Gained>,
    pub shown: Vec<Shown>,
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/versions.rs"]
mod tests;

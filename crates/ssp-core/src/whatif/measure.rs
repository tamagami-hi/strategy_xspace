use crate::whatif::alone::{Needed, Tried};
use crate::whatif::cells::{DayCells, day_cells};
use crate::whatif::choose::{Choice, choose};
use crate::whatif::days::TradingDays;
use crate::whatif::errors::{DayErrors, Dialled, NO_DIAL, SIMPLE, day_errors};
use crate::whatif::fast::largest_within_an_hour;
use crate::whatif::form::{Dial, Form, Key, Kind, Way};
use crate::whatif::judge::{Judged, Missed, OUTSIDE};
use crate::whatif::limits::Limits;
use crate::whatif::lock::ChainPermit;
use crate::whatif::make::{Ranges, Ruled, YearRule, make_year, median};
use crate::whatif::marks::{Mark, Scope, marks};
use crate::whatif::nights::{Evening, Morning, Night, evening, morning, nights, nights_left_out};
use crate::whatif::numbers::Numbers;
use crate::whatif::own::{OwnDay, own_day};
use crate::whatif::rule::ChosenRule;
use crate::whatif::threads::spread;
use crate::whatif::times::{DayTimes, Making, Times, day_times};
use std::collections::BTreeSet;
use time::Date;

pub const NO_RULE: &str = "no_rule_for_its_year";
pub const NO_OPTION: &str = "no_option_priced";
pub const TESTED_FROM: i32 = 2020;
const WIDENED_AT_MOST: usize = 3;
const FINER_AT_MOST: usize = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct Looked {
    pub date: Date,
    pub days_left: usize,
    pub largest: [f64; Way::ALL.len()],
    pub forward_gap: Option<f64>,
    pub missed: Missed,
}

pub type LeftOut = Vec<(Date, String)>;

#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    pub numbers: Numbers,
    pub looked: Vec<Looked>,
    pub left_out: LeftOut,
    pub years: Vec<YearRule>,
    pub errors: Vec<DayErrors>,
    pub choice: Option<Choice>,
    pub marks: Vec<Mark>,
    pub own: Vec<OwnDay>,
    pub nights: Vec<Night>,
    pub nights_left_out: LeftOut,
    pub untested_years: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Examined {
    pub errors: Vec<DayErrors>,
    pub left_out: LeftOut,
    pub marks: Vec<Mark>,
}

pub type Read = Result<Judged, String>;

#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    pub numbers: Numbers,
    pub limits: Limits,
    pub tested_from: i32,
    pub threads: usize,
}

pub fn measure<P: ChainPermit>(
    trading: &TradingDays,
    days: &[P],
    setting: &Setting,
    read: impl Fn(&P) -> Read + Sync,
) -> Measured {
    let threads = setting.threads;
    let run = Run { threads, read };
    let every: Vec<&P> = days.iter().collect();
    let mut numbers = setting.numbers.clone();
    let times = run.times(&every, &numbers);
    let needed = Needed::by(&times);
    let (mut widened, mut refined) = (0, 0);
    let (first, mut left_out) = loop {
        let (held, left_out) = run.each(&every, |judged| looked_at(judged, &numbers, &needed));
        let first = First::of(held);
        let made = made(&first.cells, &times, &numbers, Ranges::None, threads);
        if widened < WIDENED_AT_MOST && !made.iter().all(YearRule::all_inside) {
            numbers = numbers.wider();
            widened += 1;
            continue;
        }
        match numbers.finer(&best_dials(&made)) {
            Some(finer) if refined < FINER_AT_MOST => numbers = finer,
            _ => break (first, left_out),
        }
        refined += 1;
    };
    let years = made(&first.cells, &times, &numbers, Ranges::Drawn, threads);
    let nights = nights(&first.evenings, &first.mornings, trading, &numbers);
    let dates = first.looked.iter().map(|day| (day.date, day.days_left));
    let ends = (&first.evenings[..], &first.mornings[..]);
    let nights_left_out = nights_left_out(&dates.collect::<Vec<_>>(), ends, &nights, trading);
    let looked = first.looked;
    let of_year = |date: Date| years.iter().find(|rule| rule.year == date.year());
    let planned = every.iter().map(|day| day.date().year());
    let planned: BTreeSet<i32> = planned
        .filter(|year| *year >= setting.tested_from)
        .collect();
    let mut read = every;
    read.retain(|day| looked.iter().any(|held| held.date == day.date()));
    let ruled = |day: &&P| of_year(day.date()).is_some();
    let (tested, making): (Vec<&P>, Vec<&P>) = read.iter().copied().partition(ruled);
    left_out.extend(making.iter().map(|day| (day.date(), NO_RULE.to_string())));
    let (errors, unread) = run.each(&tested, |judged| {
        let rule = of_year(judged.day.date).ok_or(NO_RULE)?;
        let ruled: Vec<Ruled<'_>> = Form::all().map(|form| Ruled { form, rule }).collect();
        let dialled: Vec<&dyn Dialled> = ruled.iter().map(|rule| rule as &dyn Dialled).collect();
        priced(day_errors(judged, numbers.start_every, &dialled))
    });
    left_out.extend(unread);
    let choice = choose(&errors, numbers.redraws);
    let years_tested: BTreeSet<i32> = errors.iter().map(|day| day.date.year()).collect();
    let untested_years: Vec<i32> = planned.difference(&years_tested).copied().collect();
    let judged = choice.as_ref().filter(|_| untested_years.is_empty());
    let marks = judged.map_or_else(Vec::new, |choice| {
        let rule = SIMPLE + choice.form.at();
        let of = (Scope::FreeDays, &setting.limits);
        marks(&errors, rule, of, numbers.redraws)
    });
    let own = choice.as_ref().map(|choice| {
        let form = choice.form;
        let (own, unread) = run.each(&read, |judged| {
            let year = judged.day.date.year();
            let rule = of_year(judged.day.date).or_else(|| years.iter().find(|r| r.year > year));
            let rule = rule.ok_or(NO_RULE)?;
            Ok(own_day(judged, rule.year, &Ruled { form, rule }))
        });
        left_out.extend(unread);
        own
    });
    Measured {
        own: own.unwrap_or_default(),
        nights,
        nights_left_out,
        untested_years,
        numbers,
        looked,
        left_out,
        years,
        errors,
        choice,
        marks,
    }
}

pub fn examine<P: ChainPermit>(
    days: &[P],
    (rule, scope): (&ChosenRule, Option<Scope>),
    setting: &Setting,
    read: impl Fn(&P) -> Read + Sync,
) -> Examined {
    let run = Run {
        threads: setting.threads,
        read,
    };
    let numbers = &setting.numbers;
    let every: Vec<&P> = days.iter().collect();
    let (errors, left_out) = run.each(&every, |judged| {
        let in_year = rule.for_year(judged.day.date.year()).ok_or(NO_RULE)?;
        priced(day_errors(judged, numbers.start_every, &[&in_year]))
    });
    Examined {
        marks: scope.map_or_else(Vec::new, |scope| {
            marks(&errors, SIMPLE, (scope, &setting.limits), numbers.redraws)
        }),
        errors,
        left_out,
    }
}

fn priced(errors: DayErrors) -> Result<DayErrors, &'static str> {
    match (errors.rows.is_empty(), errors.missed.contains_key(NO_DIAL)) {
        (false, _) => Ok(errors),
        (true, true) => Err(NO_DIAL),
        (true, false) => Err(NO_OPTION),
    }
}

struct Run<F> {
    threads: usize,
    read: F,
}

impl<F> Run<F> {
    fn times<P: ChainPermit>(&self, days: &[&P], numbers: &Numbers) -> Vec<Times>
    where
        F: Fn(&P) -> Read + Sync,
    {
        let threads = self.threads;
        let making = |tried| Making {
            numbers,
            tried,
            ranges: Ranges::Drawn,
            threads,
        };
        let read = |tried: &Tried| {
            let (held, _) = self.each(days, |judged| Ok(day_times(judged, numbers, tried)));
            held
        };
        let tried = Tried::drifts(numbers);
        let held = read(&tried);
        let first: Vec<Times> = years_after(&held)
            .map(|year| making(&tried).drifts(&held, year))
            .collect();
        let tried = Tried::times(&Needed::by(&first));
        let held = read(&tried);
        let with = |first: &Times| making(&tried).with(&held, first);
        first.iter().map(with).collect()
    }

    fn each<P: ChainPermit, T: Send>(
        &self,
        days: &[&P],
        work: impl Fn(&Judged) -> Result<T, &'static str> + Sync,
    ) -> (Vec<T>, LeftOut)
    where
        F: Fn(&P) -> Read + Sync,
    {
        let done = spread(self.threads, days, |day| {
            let named = |reason: String| (day.date(), reason);
            let judged = (self.read)(day).map_err(named)?;
            work(&judged).map_err(|reason| named(reason.to_string()))
        });
        let (mut held, mut left_out) = (Vec::new(), Vec::new());
        for found in done {
            match found {
                Ok(value) => held.push(value),
                Err(reason) => left_out.push(reason),
            }
        }
        (held, left_out)
    }
}

type FirstLook = (Looked, DayCells, Option<Evening>, Option<Morning>);

#[derive(Default)]
struct First {
    looked: Vec<Looked>,
    cells: Vec<DayCells>,
    evenings: Vec<Evening>,
    mornings: Vec<Morning>,
}

impl First {
    fn of(held: Vec<FirstLook>) -> Self {
        let mut first = Self::default();
        for (looked, cells, evening, morning) in held {
            first.looked.push(looked);
            first.cells.push(cells);
            first.evenings.extend(evening);
            first.mornings.extend(morning);
        }
        first
    }
}

fn looked_at(
    judged: &Judged,
    numbers: &Numbers,
    needed: &Needed,
) -> Result<FirstLook, &'static str> {
    let (mut missed, mut options, mut outside) = (judged.unread.clone(), 0, 0);
    judged.each_pair(numbers.start_every, &mut missed, |pair| {
        let every = pair.contracts.iter();
        let every = every.filter(|contract| contract.reads.are_for_every_rule());
        let read = every.count() as u64;
        options += read;
        outside += pair.contracts.len() as u64 - read;
    });
    if options == 0 {
        return Err(NO_OPTION);
    }
    if outside > 0 {
        *missed.entry(OUTSIDE.to_string()).or_default() += outside;
    }
    let cells = day_cells(judged, numbers, needed);
    let looked = Looked {
        date: judged.day.date,
        days_left: judged.day.days_left,
        largest: Way::ALL.map(|way| largest_within_an_hour(&judged.minutes, judged.hours, way)),
        forward_gap: forward_gap(judged, numbers.start_every),
        missed,
    };
    Ok((looked, cells, evening(judged), morning(judged)))
}

fn forward_gap(judged: &Judged, start_every: u64) -> Option<f64> {
    let cuts = judged.starts(start_every).map(|start| judged.cut(start));
    let gaps = cuts.filter_map(|cut| cut.ok()?.forward_gap.map(f64::abs));
    median(gaps.collect())
}

fn years_after(days: &[DayTimes]) -> impl Iterator<Item = i32> {
    let years = days.iter().map(|day| day.date.year());
    let first = years.clone().min();
    let span = first.zip(years.max());
    span.into_iter()
        .flat_map(|(first, last)| first + 1..=last + 1)
}

fn made(
    cells: &[DayCells],
    times: &[Times],
    numbers: &Numbers,
    ranges: Ranges,
    threads: usize,
) -> Vec<YearRule> {
    times
        .iter()
        .map(|times| make_year(cells, times, numbers, ranges, threads))
        .filter(|rule| !rule.is_empty())
        .collect()
}

fn best_dials(years: &[YearRule]) -> Vec<f64> {
    let mut found = Vec::new();
    for rule in years {
        for form in Form::all().filter(|form| form.kind != Kind::GrowsWithTheMove) {
            for made in Key::all().filter_map(|key| rule.at(form, key)) {
                match made.dial {
                    Dial::One { dial } => found.push(dial),
                    Dial::CalmAndNervous { calm, nervous, .. } => found.extend([calm, nervous]),
                    Dial::GrowsWithTheMove { .. } => {}
                }
            }
        }
    }
    found
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/measure.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/measure_left_out.rs"]
mod left_out_tests;

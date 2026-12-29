use crate::whatif::alone::{Needed, Tried};
use crate::whatif::bends_read::Bends;
use crate::whatif::days::TradingDays;
use crate::whatif::errors::{DayErrors, Dialled, NO_DIAL, SIMPLE, day_errors};
use crate::whatif::form::Form;
use crate::whatif::judge::Judged;
use crate::whatif::limits::Limits;
use crate::whatif::lock::ChainPermit;
use crate::whatif::make::{Ranges, Ruled, YearRule};
use crate::whatif::marks::{Mark, Scope, marks};
use crate::whatif::memory::Memory;
use crate::whatif::nights::{Night, nights, nights_left_out};
use crate::whatif::numbers::Numbers;
use crate::whatif::own::{OwnDay, own_day};
use crate::whatif::rule::ChosenRule;
use crate::whatif::search::{FirstLook, Looked, Month, Search, Settled, looked_at, month};
use crate::whatif::threads::spread;
use crate::whatif::times::{Times, day_times, made_in_passes};
use crate::whatif::versions::{
    DialsOf, Remembering, SHOWN, Version, gained, memories, memory_of, remembered, shown,
};
use std::collections::BTreeSet;
use time::Date;

pub const NO_RULE: &str = "no_rule_for_its_year";
pub const NO_OPTION: &str = "no_option_priced";
pub const TESTED_FROM: i32 = 2020;

pub type LeftOut = Vec<(Date, String)>;

#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    pub looked: Vec<Looked>,
    pub left_out: LeftOut,
    pub kept: Version,
    pub beside: Version,
    pub remembering: Remembering,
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
    pub dials: DialsOf,
    pub bends: Bends,
    pub form: Option<Form>,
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
    let search = run.search(&every, setting);
    let Settled {
        numbers,
        first,
        mut left_out,
    } = search.settled(&setting.numbers);
    let years = search.made(&first.cells, &numbers, Ranges::Drawn, |_, _| {
        Memory::AllAlike
    });
    let nights = nights(&first.evenings, &first.mornings, trading, &numbers);
    let dates = first.looked.iter().map(|day| (day.date, day.days_left));
    let ends = (&first.evenings[..], &first.mornings[..]);
    let nights_left_out = nights_left_out(&dates.collect::<Vec<_>>(), ends, &nights, trading);
    let looked = first.looked;
    let planned = every.iter().map(|day| day.date().year());
    let planned: BTreeSet<i32> = planned
        .filter(|year| *year >= setting.tested_from)
        .collect();
    let mut read = every.clone();
    read.retain(|day| looked.iter().any(|held| held.date == day.date()));
    let ruled = |day: &&P| of_year(&years, day.date()).is_some();
    let (tested, making): (Vec<&P>, Vec<&P>) = read.iter().copied().partition(ruled);
    left_out.extend(making.iter().map(|day| (day.date(), NO_RULE.to_string())));
    let tried = search.remembered(&numbers, first.cells);
    let months: BTreeSet<Month> = tested.iter().map(|day| month(day.date())).collect();
    let months = search.by_the_month(&tried, &months);
    let start_every = numbers.start_every;
    let (errors, unread) = run.each(&tested, |judged| {
        let date = judged.day.date;
        let alike = of_year(&years, date).ok_or(NO_RULE)?;
        let alike = Form::all().map(|form| Ruled { form, rule: alike });
        let alike = priced(errors_of(judged, start_every, alike.collect()))?;
        let by_the_year = tried.made.iter().map(|years| of_year(years, date));
        let by_the_year: Option<Vec<&YearRule>> = by_the_year.collect();
        let by_the_year = by_the_year.ok_or(NO_RULE)?.into_iter();
        let by_the_month = months.get(&month(date)).ok_or(NO_RULE)?.iter();
        let ruled = by_the_year
            .flat_map(|rule| Form::all().map(move |form| Ruled { form, rule }))
            .chain(by_the_month.map(|rule| Ruled { form: SHOWN, rule }));
        Ok((alike, errors_of(judged, start_every, ruled.collect())))
    });
    left_out.extend(unread);
    let (alike, errors): (Vec<DayErrors>, Vec<DayErrors>) = errors.into_iter().unzip();
    let years_tested: BTreeSet<i32> = alike.iter().map(|day| day.date.year()).collect();
    let untested_years: Vec<i32> = planned.difference(&years_tested).copied().collect();
    let limits = untested_years.is_empty().then_some(&setting.limits);
    let ruled: Vec<i32> = years.iter().map(|rule| rule.year).collect();
    let memories = memories(&errors, &ruled, numbers.least_days_to_remember);
    let its_own = |year, form| memory_of(&memories, year, form);
    let by_memory = search.made(&tried.cells, &tried.numbers, Ranges::Drawn, its_own);
    let chosen = remembered(&errors, &alike, &memories);
    let judged = (limits, setting.form);
    let alike = Version::of((DialsOf::EveryDayAlike, numbers), years, alike, judged);
    let by_memory = Version::of(
        (DialsOf::EachYearsMemory, tried.numbers),
        by_memory,
        chosen,
        judged,
    );
    let remembering = Remembering {
        gained: gained(&alike, &by_memory),
        shown: shown(&errors),
        memories,
    };
    let (kept, beside) = match setting.dials {
        DialsOf::EveryDayAlike => (alike, by_memory),
        DialsOf::EachYearsMemory => (by_memory, alike),
    };
    let own = kept.choice.as_ref().map(|choice| {
        let form = choice.form;
        let (own, unread) = run.each(&read, |judged| {
            let date = judged.day.date;
            let rule = of_year(&kept.years, date);
            let later = || kept.years.iter().find(|rule| rule.year > date.year());
            let rule = rule.or_else(later).ok_or(NO_RULE)?;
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
        looked,
        left_out,
        kept,
        beside,
        remembering,
    }
}

pub fn made_from<P: ChainPermit>(
    days: &[&P],
    setting: &Setting,
    read: impl Fn(&P) -> Read + Sync,
) -> Vec<YearRule> {
    let threads = setting.threads;
    let run = Run { threads, read };
    let search = run.search(days, setting);
    let settled = search.settled(&setting.numbers);
    let cells = &settled.first.cells;
    search.made(cells, &settled.numbers, Ranges::Drawn, |_, _| {
        Memory::AllAlike
    })
}

fn of_year(years: &[YearRule], date: Date) -> Option<&YearRule> {
    years.iter().find(|rule| rule.year == date.year())
}

fn errors_of(judged: &Judged, start_every: u64, ruled: Vec<Ruled<'_>>) -> DayErrors {
    let dialled: Vec<&dyn Dialled> = ruled.iter().map(|rule| rule as &dyn Dialled).collect();
    day_errors(judged, start_every, &dialled)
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
    fn search<P: ChainPermit>(
        &self,
        days: &[&P],
        setting: &Setting,
    ) -> Search<impl Fn(&Numbers, &Needed) -> (Vec<FirstLook>, LeftOut)>
    where
        F: Fn(&P) -> Read + Sync,
    {
        let mut times = self.times(days, (&setting.numbers, &setting.bends));
        times.retain(|times| times.year >= setting.tested_from);
        let needed = Needed::to_learn(setting.numbers.learns, &times);
        Search {
            look: |numbers: &Numbers, needed: &Needed| {
                self.each(days, |judged| looked_at(judged, numbers, needed))
            },
            needed,
            times,
            threads: self.threads,
        }
    }

    fn times<P: ChainPermit>(&self, days: &[&P], (numbers, bends): (&Numbers, &Bends)) -> Vec<Times>
    where
        F: Fn(&P) -> Read + Sync,
    {
        let read = |tried: &Tried| {
            let (held, _) = self.each(days, |judged| Ok(day_times(judged, numbers, tried)));
            held
        };
        let tried = Tried::drifts_with(numbers, bends);
        made_in_passes((numbers, bends, self.threads), &tried, read)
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/measure.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/measure_left_out.rs"]
mod left_out_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/measure_bent.rs"]
mod bent_tests;

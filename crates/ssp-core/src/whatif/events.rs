mod cases;
mod kinds;
mod went;

pub use kinds::{By, Entered, Kind, is_told_by};

use crate::clock::unix_second;
use crate::results::settings::iso_date;
use crate::tables::SessionRow;
use crate::whatif::behind::Behind;
use crate::whatif::days::{Index, TradingDays};
use crate::whatif::events::cases::{Around, Case, Such};
use crate::whatif::events::went::{Span, Usual, middle};
use crate::whatif::known::Known;
use crate::whatif::past_table::PastTable;
use crate::whatif::paths::Paths;
use crate::whatif::spot::MINUTE;
use serde::Serialize;
use std::collections::BTreeMap;
use time::{Date, Time};

pub const FEW_PAST_DAYS: usize = 140;
const NAMED: usize = 20;
const LEAST_FOR_A_MIDDLE: usize = 3;
const QUARTER_HOUR: u16 = 15;
const HOUR: u16 = 60;
const MILLIS: u64 = 1000;
const THOUSANDTHS: f64 = 1000.0;

#[derive(Debug, Clone, Copy)]
pub struct Earlier<'a> {
    pub index: Index,
    pub table: &'a PastTable,
    pub trading: &'a TradingDays,
    pub sessions: &'a [SessionRow],
    pub entered: &'a [Entered],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Explained {
    pub kind: Kind,
    pub at_ts: Option<u64>,
    pub is_monthly: Option<bool>,
    pub gap: Option<Gap>,
    pub earlier: EarlierDays,
    pub drawn_from: Option<DrawnFrom>,
    pub quarter_hour: Option<QuarterHour>,
    pub stretches: Vec<Stretch>,
    pub days: Vec<DayOfItsKind>,
    pub missing: BTreeMap<&'static str, &'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Gap {
    pub percent: f64,
    pub times_usual: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct EarlierDays {
    pub days: usize,
    pub not_read: usize,
    pub without_a_minute: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DrawnFrom {
    pub days: usize,
    pub such: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct QuarterHour {
    pub days: usize,
    pub middle_percent: Option<f64>,
    pub furthest_percent: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Stretch {
    pub by: By,
    pub from_ts: u64,
    pub to_ts: u64,
    pub drawn_percent: Option<f64>,
    pub days: usize,
    pub further: usize,
    pub middle_times: Option<f64>,
    pub furthest_times: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DayOfItsKind {
    #[serde(with = "iso_date")]
    pub day: Date,
    pub at_ts: Option<u64>,
    pub words: Option<String>,
    pub percent: Option<f64>,
    pub went: Vec<Option<Went>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Went {
    pub percent: f64,
    pub times: Option<f64>,
}

fn rounded(value: f64) -> f64 {
    (value * THOUSANDTHS).round() / THOUSANDTHS
}

fn stamp(date: Date, minute: u16) -> u64 {
    (unix_second(date, Time::MIDNIGHT) + u64::from(minute) * MINUTE) * MILLIS
}

fn middle_of(values: &[f64]) -> Option<f64> {
    let enough = values.len() >= LEAST_FOR_A_MIDDLE;
    enough.then(|| middle(values.to_vec()))?.map(rounded)
}

fn furthest_of(values: &[f64]) -> Option<f64> {
    values.iter().copied().reduce(f64::max).map(rounded)
}

pub fn explained(
    known: &Known,
    earlier: Earlier<'_>,
    (paths, behind): (&Paths, &Behind),
) -> Vec<Explained> {
    let around = Around::of(known, earlier, (paths, behind));
    let cases = around.cases().into_iter();
    cases.map(|case| around.explained(&case)).collect()
}

struct Asked {
    by: By,
    span: Span,
    told: Option<f64>,
}

impl Around<'_> {
    fn asked(&self, case: &Case<'_>) -> Vec<Asked> {
        let (now, close) = (self.now, self.close);
        if case.kind.is_announced() && case.at.is_none() {
            return Vec::new();
        }
        let begins = case.at.unwrap_or(now);
        let from = begins.max(now);
        let stretches = case.kind.stretches().iter();
        let spans = stretches.map(|by| {
            let to = match by {
                By::QuarterHour => begins + QUARTER_HOUR,
                By::Hour => begins + HOUR,
                By::Close => close,
            };
            let span = Span {
                seen_at: now,
                from,
                to: to.min(close),
            };
            (*by, span)
        });
        let left = spans.filter(|(_, span)| span.from < span.to);
        left.map(|(by, span)| Asked {
            by,
            span,
            told: self.drawn(span),
        })
        .collect()
    }

    fn explained(&self, case: &Case<'_>) -> Explained {
        let asked = self.asked(case);
        let mut usual = Usual::of(self.ordinary());
        let mut went: Vec<Vec<Option<Went>>> = Vec::new();
        for such in &case.days {
            let mut one = |asked: &Asked| {
                let then = such.span(case, asked)?;
                let percent = such.day.went(then.from, then.to)?;
                let told = asked.told.map(|told| told / self.vix);
                let times = told.and_then(|told| usual.times(&such.day, (then, asked.span), told));
                Some(Went {
                    percent: rounded(percent),
                    times: times.map(rounded),
                })
            };
            went.push(asked.iter().map(&mut one).collect());
        }
        let stretches = asked.iter().enumerate().map(|(place, asked)| {
            let of = went.iter().filter_map(|went| went[place]?.times);
            let times: Vec<f64> = of.collect();
            Stretch {
                by: asked.by,
                from_ts: stamp(self.date, asked.span.from),
                to_ts: stamp(self.date, asked.span.to),
                drawn_percent: asked.told.map(rounded),
                days: times.len(),
                further: times.iter().filter(|times| **times > 1.0).count(),
                middle_times: middle_of(&times),
                furthest_times: furthest_of(&times),
            }
        });
        let stretches: Vec<Stretch> = stretches.collect();
        let without = case.days.iter().filter(|such| such.at.is_none()).count();
        Explained {
            kind: case.kind,
            at_ts: case.at.map(|at| stamp(self.date, at)),
            is_monthly: case.is_monthly,
            gap: case.gap,
            earlier: EarlierDays {
                days: case.days.len(),
                not_read: case.not_read,
                without_a_minute: without * usize::from(case.kind.is_announced()),
            },
            drawn_from: self.drawn_from(case),
            quarter_hour: case.quarter_hour(),
            missing: missing(case, &stretches),
            days: named(case, went),
            stretches,
        }
    }
}

impl Such<'_> {
    fn span(&self, case: &Case<'_>, asked: &Asked) -> Option<Span> {
        if !case.kind.is_announced() {
            return Some(asked.span);
        }
        let then = asked.span.moved(case.at?, self.at?)?;
        Some(match asked.by {
            By::Close => Span {
                to: asked.span.to,
                ..then
            },
            By::QuarterHour | By::Hour => then,
        })
    }
}

impl Case<'_> {
    fn quarter_hour(&self) -> Option<QuarterHour> {
        let after = |such: &Such<'_>| such.day.went(such.at?, such.at? + QUARTER_HOUR);
        self.kind.is_announced().then(|| {
            let went: Vec<f64> = self.days.iter().filter_map(after).collect();
            QuarterHour {
                days: went.len(),
                middle_percent: middle_of(&went),
                furthest_percent: furthest_of(&went),
            }
        })
    }
}

fn missing(case: &Case<'_>, stretches: &[Stretch]) -> BTreeMap<&'static str, &'static str> {
    let mut missing = BTreeMap::new();
    let unknown = case.kind.is_announced() && case.at.is_none();
    if unknown {
        missing.insert("at_ts", "minute_not_entered");
    }
    if case.days.is_empty() {
        missing.insert("days", "no_earlier_day");
    }
    if stretches.is_empty() {
        let why = match case.kind {
            Kind::FewDays => "the_paths_are_made_of_them",
            Kind::Halt => "nothing_is_drawn_after",
            _ if unknown => "minute_not_entered",
            _ => "no_stretch_left",
        };
        missing.insert("stretches", why);
    }
    let few = |stretch: &Stretch| (1..LEAST_FOR_A_MIDDLE).contains(&stretch.days);
    if stretches.iter().any(few) {
        missing.insert("middle_times", "fewer_than_three_days");
    }
    missing
}

fn named(case: &Case<'_>, went: Vec<Vec<Option<Went>>>) -> Vec<DayOfItsKind> {
    let far = went.iter().map(|went| {
        let longest = went.last().copied().flatten();
        longest.and_then(|went| went.times).unwrap_or_default()
    });
    let furthest = far.enumerate().max_by(|a, b| a.1.total_cmp(&b.1));
    let furthest = furthest.filter(|(_, times)| *times > 0.0).map(|(at, _)| at);
    let days = case.days.iter().zip(went).enumerate();
    let shown = days.filter(|(at, _)| *at < NAMED || Some(*at) == furthest);
    shown
        .map(|(_, (such, went))| {
            let day = such.day.then.date();
            DayOfItsKind {
                day,
                at_ts: such.at.map(|at| stamp(day, at)),
                words: such.words.map(str::to_string),
                percent: such.percent.map(rounded),
                went,
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/events.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/events/other_kinds.rs"]
mod other_kinds_tests;

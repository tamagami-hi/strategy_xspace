use crate::whatif::alike::{COUNTS_FROM, days_alike};
use crate::whatif::behind::Behind;
use crate::whatif::events::kinds::{Kind, Night, Nights, is_told_by, on_an_expiry};
use crate::whatif::events::went::{DayBefore, Span, away, drawn};
use crate::whatif::events::{DrawnFrom, Earlier, Entered, FEW_PAST_DAYS, Gap, rounded};
use crate::whatif::known::Known;
use crate::whatif::monthly::is_monthly;
use crate::whatif::past::minute_of;
use crate::whatif::past_day::NightKind;
use crate::whatif::paths::Paths;
use crate::whatif::spot::Hours;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

const LARGE_FROM: f64 = 1.5;
const HALTS_FROM: f64 = 10.0;

pub(super) struct Such<'a> {
    pub day: DayBefore<'a>,
    pub at: Option<u16>,
    pub words: Option<&'a str>,
    pub percent: Option<f64>,
}

impl<'a> Such<'a> {
    fn of(day: &DayBefore<'a>) -> Self {
        Self {
            day: *day,
            at: None,
            words: None,
            percent: None,
        }
    }
}

pub(super) struct Case<'a> {
    pub kind: Kind,
    pub at: Option<u16>,
    pub is_monthly: Option<bool>,
    pub gap: Option<Gap>,
    pub not_read: usize,
    pub days: Vec<Such<'a>>,
}

impl<'a> Case<'a> {
    fn of(kind: Kind, days: Vec<Such<'a>>) -> Self {
        Self {
            kind,
            at: None,
            is_monthly: None,
            gap: None,
            not_read: 0,
            days,
        }
    }
}

pub(super) struct Around<'a> {
    pub date: Date,
    pub now: u16,
    pub close: u16,
    pub vix: f64,
    known: &'a Known,
    earlier: Earlier<'a>,
    paths: &'a Paths,
    behind: &'a Behind,
    days: Vec<DayBefore<'a>>,
}

impl<'a> Around<'a> {
    pub fn of(
        known: &'a Known,
        earlier: Earlier<'a>,
        (paths, behind): (&'a Paths, &'a Behind),
    ) -> Self {
        let (date, now) = (known.date(), known.minute());
        let days = earlier.table.days_before(date).filter_map(|then| {
            let hours = Hours::of(earlier.sessions, earlier.index, then.date())?;
            let evening = then.day_before();
            let before = earlier.trading.before(then.date());
            Some(DayBefore {
                then,
                closes: minute_of(then.date(), hours.close),
                evening: evening.filter(|held| before == Some(held.date())),
            })
        });
        Self {
            date,
            now,
            close: now + (paths.minutes() - 1) as u16,
            vix: known.india_vix().unwrap_or(f64::NAN),
            known,
            days: days.collect(),
            earlier,
            paths,
            behind,
        }
    }

    pub fn drawn(&self, span: Span) -> Option<f64> {
        let place = |minute: u16| usize::from(minute - self.now);
        drawn(self.paths, place(span.from), place(span.to))
    }

    pub fn ordinary(&self) -> Vec<DayBefore<'a>> {
        let entered = self.earlier.entered.iter().map(|event| event.date);
        let marked: BTreeSet<Date> = entered.collect();
        let days = self.days.iter().copied();
        days.filter(|day| !marked.contains(&day.then.date()))
            .collect()
    }

    pub fn drawn_from(&self, case: &Case<'_>) -> Option<DrawnFrom> {
        if matches!(case.kind, Kind::FewDays | Kind::Halt) {
            return None;
        }
        let such: BTreeSet<Date> = case.days.iter().map(|such| such.day.then.date()).collect();
        let begins = case.at.unwrap_or(self.now).max(self.now);
        let place = self.paths.from + usize::from(begins - self.now);
        let mut runs = self.paths.runs.iter();
        let run = runs.rfind(|drawn| drawn.run.from <= place)?;
        let lenders = self.behind.lenders(run.run);
        let dates = lenders.iter().map(|then| self.behind.walk(then).date);
        Some(DrawnFrom {
            days: lenders.len(),
            such: dates.filter(|date| such.contains(date)).count(),
        })
    }

    pub fn cases(&self) -> Vec<Case<'a>> {
        let entered = Kind::ENTERED.into_iter();
        let mut cases: Vec<Case<'a>> = entered.filter_map(|kind| self.entered(kind)).collect();
        cases.extend(self.large_gap());
        cases.extend(self.expiry());
        cases.extend(self.few_days());
        cases.extend(self.halt());
        cases
    }

    fn newest_first(&self) -> impl Iterator<Item = &DayBefore<'a>> {
        self.days.iter().rev()
    }

    fn entered(&self, kind: Kind) -> Option<Case<'a>> {
        let of_its_kind = self.earlier.entered.iter();
        let of_its_kind = of_its_kind.filter(|event| event.kind == kind);
        let events: BTreeMap<Date, &'a Entered> =
            of_its_kind.map(|event| (event.date, event)).collect();
        let today = events.get(&self.date)?;
        if !is_told_by(self.now, &today.words) {
            return None;
        }
        let before = events.range(..self.date).count();
        let days = self.newest_first().filter_map(|day| {
            let event = events.get(&day.then.date())?;
            Some(Such {
                at: event.minute(),
                words: Some(&event.words),
                ..Such::of(day)
            })
        });
        let days: Vec<Such<'a>> = days.collect();
        Some(Case {
            at: today.minute(),
            not_read: before - days.len(),
            ..Case::of(kind, days)
        })
    }

    fn night(&self) -> Option<Night> {
        let evening = self.known.evening();
        let opened = self.known.index().opened(self.known.hours().open)?;
        let before = self.earlier.trading.before(self.date)?;
        Some(Night {
            kind: NightKind::between(before, self.date),
            percent: away(opened, evening.index),
            vix: evening.vix,
        })
    }

    fn large_gap(&self) -> Option<Case<'a>> {
        let nights = Nights::of(&self.days);
        let today = self.night()?;
        let times = nights.times(&today).filter(|times| *times >= LARGE_FROM)?;
        let days = self.newest_first().filter_map(|day| {
            let night = day.night()?;
            let same_way = (night.percent > 0.0) == (today.percent > 0.0);
            let large = nights.times(&night)? >= LARGE_FROM;
            (same_way && large).then(|| Such {
                percent: Some(night.percent),
                ..Such::of(day)
            })
        });
        let open = minute_of(self.date, self.known.hours().open);
        Some(Case {
            at: Some(open),
            gap: Some(Gap {
                percent: rounded(today.percent),
                times_usual: rounded(times),
            }),
            ..Case::of(Kind::LargeGap, days.collect())
        })
    }

    fn expiry(&self) -> Vec<Case<'a>> {
        let index = self.earlier.index;
        let monthly = is_monthly(index, self.date);
        if monthly.is_none() || self.known.day().days_left > 0 {
            return Vec::new();
        }
        let of = |(kind, at): (Kind, u16)| {
            let is_such = |day: &&DayBefore<'a>| {
                let then = day.then;
                then.days_left() == 0 && is_monthly(index, then.date()) == monthly
            };
            let days = self.newest_first().filter(is_such).map(Such::of);
            Case {
                at: Some(at),
                is_monthly: monthly,
                ..Case::of(kind, days.collect())
            }
        };
        let told = on_an_expiry((index, self.date), self.now);
        told.into_iter().map(of).collect()
    }

    fn few_days(&self) -> Option<Case<'a>> {
        let mut runs = self.paths.runs.iter();
        if runs.all(|drawn| drawn.days >= FEW_PAST_DAYS) {
            return None;
        }
        let alike = days_alike(self.known, self.earlier.table, self.earlier.trading);
        let mut alike: Vec<(f64, Date)> = alike
            .filter(|then| then.weight >= COUNTS_FROM)
            .map(|then| (then.weight, then.day.date()))
            .collect();
        if alike.len() >= FEW_PAST_DAYS {
            return None;
        }
        alike.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        let held = alike.iter().filter_map(|(_, date)| {
            let days = &self.days;
            let place = days.binary_search_by_key(date, |day| day.then.date());
            Some(Such::of(&days[place.ok()?]))
        });
        Some(Case::of(Kind::FewDays, held.collect()))
    }

    fn halt(&self) -> Option<Case<'a>> {
        if self.paths.halted == 0 {
            return None;
        }
        let days = self.newest_first().filter_map(|day| {
            let stood = day.since_the_evening()?;
            (stood >= HALTS_FROM).then(|| Such {
                percent: Some(stood),
                ..Such::of(day)
            })
        });
        Some(Case::of(Kind::Halt, days.collect()))
    }
}

use crate::clock::unix_second;
use crate::whatif::days::TradingDays;
use crate::whatif::form::{After, Group};
use crate::whatif::growth::Growth;
use crate::whatif::judge::{Judged, Missed};
use crate::whatif::nights::{Evening, Morning, ends_of_the_night};
use crate::whatif::rules::{Alone, Dials, Rule};
use crate::whatif::span::{Pair, SIMPLE, Span, Strikes, Sums};
use crate::whatif::spot::MINUTE;
use std::collections::{BTreeMap, BTreeSet};
use time::macros::time;
use time::{Date, Time};

pub const NEAR: [usize; 2] = [0, 1];
const LAST_ON_AN_EXPIRY: Time = time!(15:15);
const HOUR: u64 = 3600;
const STILL_EVERY: u64 = 300;
const STILL_AT_ITS_END: f64 = 0.0005;
const STILL_ALL_ALONG: f64 = 0.0015;
pub const WITH_DRIFT: &str = "with_drift_";
pub const STILL_HOUR: &str = "still_hour_";
pub const WITH_THE_BEND: &str = "with_the_bend_";
pub const ON_THE_SAME: &str = "on_the_same_options_";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Morning,
    Midday,
    Afternoon,
    Last,
    Day,
    Night,
}

impl Part {
    const STILL: [Self; 3] = [Self::Morning, Self::Midday, Self::Afternoon];
    pub const JUDGED_AFTER: [After; 4] = [After::Fifteen, After::Sixty, After::Long, After::Close];

    pub fn judged(days_left: usize) -> &'static [Self] {
        match days_left {
            0 => &[Self::Morning, Self::Midday, Self::Afternoon, Self::Last],
            1 => &[Self::Day, Self::Night],
            _ => &[],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Morning => "09:30_to_11:20",
            Self::Midday => "11:20_to_13:25",
            Self::Afternoon => "13:25_to_15:00",
            Self::Last => "15:00_to_the_last_minute",
            Self::Day => "09:30_to_the_close",
            Self::Night => "the_close_to_09:20",
        }
    }

    pub fn is_by_day(self) -> bool {
        !matches!(self, Self::Last | Self::Night)
    }

    pub fn proves(self) -> &'static str {
        match self {
            Self::Last => "the_average",
            _ => "the_clock",
        }
    }

    pub fn after(self) -> Option<After> {
        match self {
            Self::Morning | Self::Midday => Some(After::Long),
            Self::Afternoon => Some(After::Sixty),
            Self::Last => Some(After::Fifteen),
            Self::Day => Some(After::Close),
            Self::Night => None,
        }
    }

    fn of(self, day: &Judged) -> Option<(u64, u64)> {
        let at = |time| unix_second(day.day.date, time);
        let (from, to) = match self {
            Self::Morning => (at(time!(9:30)), at(time!(11:20))),
            Self::Midday => (at(time!(11:20)), at(time!(13:25))),
            Self::Afternoon => (at(time!(13:25)), at(time!(15:00))),
            Self::Last => (at(time!(15:00)), last_minute(day)),
            Self::Day => (at(time!(9:30)), last_minute(day)),
            Self::Night => return None,
        };
        (from < to && to <= last_minute(day)).then_some((from, to))
    }
}

fn last_minute(day: &Judged) -> u64 {
    match day.day.days_left {
        0 => (day.hours.close).min(unix_second(day.day.date, LAST_ON_AN_EXPIRY)),
        _ => day.hours.close,
    }
}

pub type Cells = BTreeMap<(Part, Strikes), Sums>;

#[derive(Debug, Clone, PartialEq)]
pub struct DecayOfDay {
    pub date: Date,
    pub days_left: usize,
    pub parts: Cells,
    pub with_drift: Cells,
    pub still_hours: Cells,
    pub bent: Cells,
    pub on_the_same: Cells,
    pub missed: Missed,
}

fn bent_by(growth: Growth) -> Pair<Rule> {
    drifting(Alone {
        bend: Some(growth),
        ..Alone::NOTHING
    })
}

fn drifting(alone: Alone) -> Pair<Rule> {
    [0.0, 1.0].map(|answer| Rule::Blend(Dials { alone, answer }))
}

pub fn decay_of(
    day: &Judged,
    alone: impl Fn(After, Group) -> Option<Alone>,
    bend: Option<Growth>,
) -> DecayOfDay {
    let mut found = DecayOfDay {
        date: day.day.date,
        days_left: day.day.days_left,
        parts: Cells::new(),
        with_drift: Cells::new(),
        still_hours: Cells::new(),
        bent: Cells::new(),
        on_the_same: Cells::new(),
        missed: day.unread.clone(),
    };
    for part in Part::judged(day.day.days_left) {
        let Some((from, to)) = part.of(day) else {
            continue;
        };
        let span = match Span::of(day, (from, to)) {
            Ok(span) => span,
            Err(reason) => {
                *found.missed.entry(reason).or_default() += 1;
                continue;
            }
        };
        let named =
            |held: BTreeMap<Strikes, Sums>| held.into_iter().map(|(at, sums)| ((*part, at), sums));
        let first = span.passed(SIMPLE, &mut found.missed);
        if let Some(growth) = bend.filter(|_| part.is_by_day()) {
            let mut missed = Missed::new();
            let [same, bent] = span.passed_alike([SIMPLE, bent_by(growth)], &mut missed);
            found.on_the_same.extend(named(same));
            found.bent.extend(named(bent));
            add_named(&mut found.missed, WITH_THE_BEND, missed);
        }
        found.parts.extend(named(first));
        let group = Group::of(&day.day, day.clock().settles(), from);
        if let Some(alone) = part.after().and_then(|after| alone(after, group)) {
            let mut missed = Missed::new();
            let second = span.passed(drifting(alone), &mut missed);
            found.with_drift.extend(named(second));
            add_named(&mut found.missed, WITH_DRIFT, missed);
        }
    }
    for part in Part::STILL {
        let Some(from) = part.of(day).and_then(|span| still_hour(day, span)) else {
            continue;
        };
        let mut missed = Missed::new();
        match Span::of(day, (from, from + HOUR)) {
            Ok(span) => {
                let held = span.passed(SIMPLE, &mut missed).into_iter();
                let held = held.map(|(at, sums)| ((part, at), sums));
                found.still_hours.extend(held);
            }
            Err(reason) => missed = Missed::from([(reason, 1)]),
        }
        add_named(&mut found.missed, STILL_HOUR, missed);
    }
    found
}

fn add_named(sums: &mut Missed, kind: &str, missed: Missed) {
    for (reason, count) in missed {
        *sums.entry(format!("{kind}{reason}")).or_default() += count;
    }
}

pub fn add_the_nights(
    days: &mut [DecayOfDay],
    evenings: &[Evening],
    mornings: &[Morning],
    trading: &TradingDays,
) {
    let judged: BTreeSet<Date> = days.iter().map(|day| day.date).collect();
    let is_judged = |next: Date| judged.contains(&next);
    for day in days.iter_mut().filter(|day| day.days_left == 1) {
        let ends = ends_of_the_night(day.date, is_judged, (evenings, mornings), trading);
        let span = ends
            .map_err(str::to_string)
            .and_then(|(evening, morning)| Span::over_night(evening, morning));
        match span {
            Ok(span) => {
                let held = span.passed(SIMPLE, &mut day.missed).into_iter();
                let held = held.map(|(at, sums)| ((Part::Night, at), sums));
                day.parts.extend(held);
            }
            Err(reason) => *day.missed.entry(reason).or_default() += 1,
        }
    }
}

fn still_hour(day: &Judged, (from, to): (u64, u64)) -> Option<u64> {
    let last = last_minute(day);
    let is_still = |start: &u64| {
        let Some(level) = day.minutes.at(*start) else {
            return false;
        };
        let off = |price: f64| (price / level - 1.0).abs();
        let end = day.minutes.at(start + HOUR);
        let path = day.minutes.within(*start, start + HOUR);
        let every_minute = path.clone().count() as u64 == HOUR / MINUTE;
        every_minute
            && end.is_some_and(|end| off(end) <= STILL_AT_ITS_END)
            && path
                .map(|(_, price)| off(price))
                .all(|off| off <= STILL_ALL_ALONG)
    };
    let mut starts = (from..to).step_by(STILL_EVERY as usize);
    starts.find(|start| start + HOUR <= last && is_still(start))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/decay.rs"]
pub(crate) mod tests;

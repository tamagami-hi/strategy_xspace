use crate::whatif::events::went::DayBefore;
use crate::whatif::past_day::NightKind;
use serde::Serialize;
use std::iter::successors;
use time::macros::date;
use time::{Date, Weekday};

const LEAST_NIGHTS: usize = 10;
const WEEK: i64 = 7;
const TUESDAYS_FROM: Date = date!(2025 - 09 - 01);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Budget,
    Policy,
    Election,
    LargeGap,
    MonthlyExpiry,
    LastHourOfExpiry,
    LastHalfHourOfExpiry,
    FewDays,
    Halt,
}

impl Kind {
    pub const ENTERED: [Self; 3] = [Self::Budget, Self::Policy, Self::Election];

    fn entered_as(self) -> Option<&'static str> {
        match self {
            Self::Budget => Some("budget"),
            Self::Policy => Some("policy"),
            Self::Election => Some("election"),
            _ => None,
        }
    }

    pub(super) fn is_announced(self) -> bool {
        matches!(self, Self::Budget | Self::Policy)
    }

    pub(super) fn stretches(self) -> &'static [By] {
        match self {
            Self::Budget => &[By::QuarterHour, By::Hour, By::Close],
            Self::Policy => &[By::QuarterHour, By::Hour],
            Self::FewDays | Self::Halt => &[],
            _ => &[By::Close],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    QuarterHour,
    Hour,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entered {
    pub date: Date,
    pub kind: Kind,
    pub words: String,
}

impl Entered {
    pub fn of(date: Date, kind: &str, words: &str) -> Option<Self> {
        let mut known = Kind::ENTERED.into_iter();
        let kind = known.find(|known| known.entered_as() == Some(kind))?;
        Some(Self {
            date,
            kind,
            words: words.to_string(),
        })
    }

    pub fn minute(&self) -> Option<u16> {
        let parts = self
            .words
            .split(|letter: char| letter != ':' && !letter.is_ascii_digit());
        let mut minutes = parts.filter_map(clock_time);
        let first = minutes.next()?;
        minutes.all(|minute| minute == first).then_some(first)
    }
}

fn clock_time(part: &str) -> Option<u16> {
    let (hours, minutes) = part.split_once(':')?;
    let two = |digits: &str| digits.len() == 2 && !digits.contains(':');
    let both = two(hours) && two(minutes);
    let number = |digits: &str| digits.parse::<u16>().ok().filter(|_| both);
    let (hours, minutes) = (number(hours)?, number(minutes)?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

pub(super) fn is_monthly(expiry: Date) -> bool {
    let settles_on = match expiry < TUESDAYS_FROM {
        true => Weekday::Thursday,
        false => Weekday::Tuesday,
    };
    let days = successors(Some(expiry), |day| day.next_day());
    let left = days.take_while(|day| day.month() == expiry.month());
    let last = left.filter(|day| day.weekday() == settles_on).last();
    last.is_none_or(|last| (last - expiry).whole_days() < WEEK)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Nights {
    usual: [Option<f64>; NightKind::ALL.len()],
}

impl Nights {
    pub fn of(days: &[DayBefore<'_>]) -> Self {
        let usual = NightKind::ALL.map(|kind| {
            let nights = days.iter().filter_map(DayBefore::night);
            let of = nights.filter(|night| night.kind == kind);
            let squares: Vec<f64> = of.map(|night| night.by_vix().powi(2)).collect();
            let count = squares.len();
            (count >= LEAST_NIGHTS).then(|| (squares.iter().sum::<f64>() / count as f64).sqrt())
        });
        Self { usual }
    }

    pub fn times(&self, night: &Night) -> Option<f64> {
        let usual = self.usual[night.kind as usize].filter(|usual| *usual > 0.0)?;
        Some(night.by_vix().abs() / usual)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Night {
    pub kind: NightKind,
    pub percent: f64,
    pub vix: f64,
}

impl Night {
    fn by_vix(&self) -> f64 {
        self.percent / self.vix
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/whatif/events/kinds.rs"]
mod tests;

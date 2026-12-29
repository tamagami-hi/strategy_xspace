use crate::whatif::days::TradingDays;
use crate::whatif::past_table::{DayThen, PastTable};
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use time::Date;

pub const FIRST_MOVE: usize = 2;
const STEADY_FROM: usize = 15;
const WEEK: usize = 5;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Walk {
    pub date: Date,
    logs: Vec<f64>,
    held: Vec<bool>,
    vix: Vec<f64>,
    squares: Vec<f64>,
    evening: Option<f64>,
    stood_still: bool,
}

impl Walk {
    pub fn of(date: Date, spot: &[Option<f64>], vix: &[Option<f64>], evening: Option<f64>) -> Self {
        let mut level = spot
            .iter()
            .flatten()
            .next()
            .map_or(f64::NAN, |spot| spot.ln());
        let mut logs = Vec::with_capacity(spot.len());
        for held in spot {
            level = held.map_or(level, f64::ln);
            logs.push(level);
        }
        Self {
            date,
            squares: squares(&logs),
            stood_still: stood_still(&logs),
            logs,
            held: spot.iter().map(Option::is_some).collect(),
            vix: vix
                .iter()
                .map(|vix| vix.unwrap_or(f64::NAN) / PERCENT)
                .collect(),
            evening: evening.map(|vix| vix / PERCENT),
        }
    }

    pub fn along(
        (date, open, to): (Date, u64, u64),
        [spot, vix]: [&Minutes; 2],
        evening: Option<f64>,
    ) -> Self {
        let ends = (open + MINUTE..=to).step_by(MINUTE as usize);
        let of = |minutes: &Minutes| -> Vec<Option<f64>> {
            let closes = ends.clone().map(|ends| minutes.at(ends));
            std::iter::once(minutes.opened(open))
                .chain(closes)
                .collect()
        };
        Self::of(date, &of(spot), &of(vix), evening)
    }

    pub(super) fn then(day: &DayThen<'_>, evening: Option<f64>, last: Option<usize>) -> Self {
        let part = |value: Option<f64>| value.map(|value| value / PERCENT);
        let until = last.map_or(usize::MAX, |last| last + 1);
        let minutes = day.minutes().take(until);
        let spot: Vec<_> = minutes
            .clone()
            .map(|minute| part(day.spot_paise(minute)))
            .collect();
        let vix: Vec<_> = minutes.map(|minute| part(day.vix_x100(minute))).collect();
        Self::of(day.date(), &spot, &vix, evening)
    }

    pub fn last(&self) -> usize {
        self.logs.len().saturating_sub(1)
    }

    pub fn logs(&self) -> &[f64] {
        &self.logs
    }

    pub fn stood_still(&self) -> bool {
        self.stood_still
    }

    pub fn holds(&self, from: usize, to: usize) -> bool {
        self.held
            .get(from..=to)
            .is_some_and(|held| held.iter().all(|held| *held))
    }

    pub fn vix(&self, at: usize) -> Option<f64> {
        let vix = match at < STEADY_FROM {
            true => self.evening?,
            false => *self.vix.get(at)?,
        };
        (vix > 0.0).then_some(vix)
    }

    pub fn squares(&self, from: usize, to: usize) -> f64 {
        self.squares[to.min(self.last())] - self.squares[from.min(self.last())]
    }
}

fn stood_still(logs: &[f64]) -> bool {
    let ends = (1..).map(|at: u64| at * MINUTE);
    let closes = ends.zip(logs.iter().copied().skip(1));
    let hours = Hours {
        open: 0,
        close: logs.len().saturating_sub(1) as u64 * MINUTE,
    };
    hours.hold_a_standstill(&Minutes::of_closes(closes))
}

pub fn squares(logs: &[f64]) -> Vec<f64> {
    let mut sum = 0.0;
    let of = |at: usize| {
        if at >= FIRST_MOVE {
            sum += (logs[at] - logs[at - 1]).powi(2);
        }
        sum
    };
    (0..logs.len()).map(of).collect()
}

#[derive(Debug, Clone, Default)]
pub struct Walks {
    days: Vec<Walk>,
    in_a_row: Vec<usize>,
}

impl Walks {
    pub fn of(
        table: &PastTable,
        before: Date,
        trading: &TradingDays,
        last_minute: impl Fn(Date) -> Option<usize>,
    ) -> Self {
        let mut walks = Self::default();
        let mut last: Option<DayThen<'_>> = None;
        for day in table.days_before(before) {
            let next = |held: &DayThen<'_>| trading.before(day.date()) == Some(held.date());
            let evening = last.filter(next).and_then(|held| held.last_vix_x100());
            let evening = evening.map(|vix| vix / PERCENT);
            let walk = Walk::then(&day, evening, last_minute(day.date()));
            walks.add(walk, trading);
            last = Some(day);
        }
        walks
    }

    pub fn add(&mut self, walk: Walk, trading: &TradingDays) {
        let last = self.days.last().map(|held| held.date);
        let follows = last.is_some() && trading.before(walk.date) == last;
        let before = self.in_a_row.last().copied().unwrap_or_default();
        self.in_a_row.push(if follows { before + 1 } else { 0 });
        self.days.push(walk);
    }

    pub fn days(&self) -> &[Walk] {
        &self.days
    }

    pub fn day_before(&self, at: usize) -> Option<&Walk> {
        let held = self.in_a_row.get(at).is_some_and(|row| *row > 0);
        held.then(|| &self.days[at - 1])
    }

    pub fn week_before(&self, at: usize) -> Option<&[Walk]> {
        let held = self.in_a_row.get(at).is_some_and(|row| *row >= WEEK);
        held.then(|| &self.days[at - WEEK..at])
    }

    pub fn last_week(&self) -> Option<&[Walk]> {
        let held = self.in_a_row.last().is_some_and(|row| row + 1 >= WEEK);
        held.then(|| &self.days[self.days.len() - WEEK..])
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/walk.rs"]
pub(crate) mod tests;

use super::lookback::{Extreme, Reach};
use super::profile::{move_between, profile};
use crate::expr::market::{Market, MinuteSeries};
use crate::expr::value::Value;
use crate::view::bars::BAR_ORIGIN;

const MINUTE: u32 = 60;

fn first_minute() -> u32 {
    let (hour, minute, second) = BAR_ORIGIN.as_hms();
    u32::from(hour) * 3_600 + u32::from(minute) * MINUTE + u32::from(second)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpikePart {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpikeRule {
    pub(crate) series: MinuteSeries,
    pub(crate) window: u32,
    pub(crate) days: usize,
    pub(crate) settle: u32,
}

#[derive(Debug, Clone, Default)]
struct Level {
    next: usize,
    before: Option<f64>,
    moves: f64,
    expected: f64,
}

impl Level {
    fn reach(&mut self, market: &dyn Market, series: MinuteSeries, shape: &[f64], done: usize) {
        let reached = shape.iter().enumerate().take(done).skip(self.next);
        for (minute, expected) in reached {
            let now = u32::try_from(minute)
                .ok()
                .and_then(|minute| market.minute(series, minute));
            let moved = self.before.zip(now);
            if let Some(moved) = moved.and_then(|(before, now)| move_between(before, now)) {
                self.moves += moved;
                self.expected += expected;
            }
            self.before = now;
        }
        self.next = self.next.max(done);
    }

    fn value(&self) -> Option<f64> {
        (self.expected > 0.0).then(|| self.moves / self.expected)
    }
}

fn fitted(market: &dyn Market, rule: SpikeRule) -> Option<Vec<f64>> {
    let minutes = usize::try_from(market.session_minutes()?).ok()?;
    profile(&market.earlier_minutes(rule.series, rule.days)?, minutes)
}

fn completed(time: u32, minutes: usize) -> usize {
    let since = time.saturating_sub(first_minute()) / MINUTE;
    usize::try_from(since).map_or(minutes, |done| done.min(minutes))
}

fn minute_from(seconds: i64) -> usize {
    let minute = (seconds + i64::from(MINUTE) - 1).div_euclid(i64::from(MINUTE));
    usize::try_from(minute.max(0)).unwrap_or(usize::MAX)
}

fn spread(shape: &[f64], time: u32, window: u32) -> Option<f64> {
    let to = i64::from(time) - i64::from(first_minute());
    let first = minute_from(to - i64::from(window));
    let end = minute_from(to).min(shape.len());
    let squares: f64 = shape.get(first..end)?.iter().map(|s| s * s).sum();
    (squares > 0.0).then(|| squares.sqrt())
}

#[derive(Debug, Clone)]
pub(crate) struct Spike {
    rule: SpikeRule,
    part: SpikePart,
    extreme: Extreme,
    shape: Option<Option<Vec<f64>>>,
    level: Level,
}

impl Spike {
    pub(crate) fn rule(&self) -> SpikeRule {
        self.rule
    }

    pub(crate) fn new(rule: SpikeRule, part: SpikePart) -> Self {
        let reach = match part {
            SpikePart::Up => Reach::Lowest,
            SpikePart::Down => Reach::Highest,
        };
        Self {
            rule,
            part,
            extreme: Extreme::new(reach, rule.window),
            shape: None,
            level: Level::default(),
        }
    }

    pub(crate) fn push(&mut self, sample: &Value, second: u64, market: &dyn Market) -> Option<f64> {
        let extreme = self.extreme.push(sample, sample, second).number();
        let rule = self.rule;
        let shape = self
            .shape
            .get_or_insert_with(|| fitted(market, rule))
            .as_deref()?;
        let time = market.time();
        let done = completed(time, shape.len());
        self.level.reach(market, rule.series, shape, done);
        if time < market.session_open()?.saturating_add(rule.settle) {
            return None;
        }
        let level = self.level.value()?;
        let spread = spread(shape, time, rule.window)?;
        let (now, extreme) = (sample.number()?, extreme?);
        let rise = match self.part {
            SpikePart::Up => (now / extreme).ln(),
            SpikePart::Down => (extreme / now).ln(),
        };
        Some(rise / (level * spread))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/indicators/spike.rs"]
mod tests;

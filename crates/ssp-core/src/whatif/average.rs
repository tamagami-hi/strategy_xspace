use crate::greeks::years_between;
use crate::whatif::clock::Clock;
use crate::whatif::spot::{MINUTE, Minutes};

const MILLIS: u64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Settling {
    Whole,
    Part { left: f64, mean: f64 },
}

impl Settling {
    pub fn at(clock: &Clock, minutes: &Minutes, second: u64) -> Option<Self> {
        Self::within(clock.window(), minutes, second)
    }

    fn within(window: Option<(u64, u64)>, minutes: &Minutes, second: u64) -> Option<Self> {
        let Some((from, to)) = window.filter(|(from, _)| second > *from) else {
            return Some(Self::Whole);
        };
        let passed = second.min(to);
        let (count, sum) = minutes
            .within(from, passed)
            .fold((0_u32, 0.0), |(count, sum), (_, price)| {
                (count + 1, sum + price)
            });
        let every_minute = (passed - from).div_ceil(MINUTE);
        (u64::from(count) == every_minute).then(|| Self::Part {
            left: to.saturating_sub(second) as f64 / (to - from) as f64,
            mean: sum / f64::from(count),
        })
    }

    pub fn standing(clock: &Clock, (settles_at, rest): (f64, f64), second: u64) -> Self {
        let Some((from, to)) = clock.window().filter(|(from, _)| second > *from) else {
            return Self::Whole;
        };
        let left = to.saturating_sub(second) as f64 / (to - from) as f64;
        Self::Part {
            left,
            mean: (settles_at - left * rest) / (1.0 - left),
        }
    }

    pub fn strike(self, strike: f64) -> f64 {
        match self {
            Self::Whole => strike,
            Self::Part { left, mean } => (strike - (1.0 - left) * mean) / left,
        }
    }

    pub fn forward(self, index: f64) -> f64 {
        match self {
            Self::Whole => index,
            Self::Part { left, mean } => (1.0 - left) * mean + left * index,
        }
    }

    pub fn share(self) -> f64 {
        match self {
            Self::Whole => 1.0,
            Self::Part { left, .. } => left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    pub tau: f64,
    pub years: f64,
    pub rate: f64,
    pub index: f64,
    pub settling: Settling,
}

impl Moment {
    pub fn at(
        clock: &Clock,
        minutes: &Minutes,
        (rate, expires): (f64, u64),
        second: u64,
    ) -> Option<Self> {
        Some(Self {
            tau: clock.left(second),
            years: years(second, expires),
            rate,
            index: minutes.at(second)?,
            settling: Settling::at(clock, minutes, second)?,
        })
    }

    pub fn without_a_clock(
        window: Option<(u64, u64)>,
        minutes: &Minutes,
        (rate, expires): (f64, u64),
        second: u64,
    ) -> Option<Self> {
        let years = years(second, expires);
        Some(Self {
            tau: years,
            years,
            rate,
            index: minutes.at(second)?,
            settling: Settling::within(window, minutes, second)?,
        })
    }

    pub fn standing(
        clock: &Clock,
        (rate, expires): (f64, u64),
        (now, rest): (Self, f64),
        second: u64,
    ) -> Self {
        let settles_at = now.settling.forward(rest);
        Self {
            tau: clock.left(second),
            years: years(second, expires),
            rate,
            index: now.index,
            settling: Settling::standing(clock, (settles_at, rest), second),
        }
    }
}

impl Moment {
    pub fn place(&self, strike: f64, forward: f64) -> Option<f64> {
        let strike = self.settling.strike(strike);
        (strike > 0.0).then(|| (strike / forward).ln() / self.tau.sqrt())
    }
}

pub(super) fn years(second: u64, expires: u64) -> f64 {
    years_between(second * MILLIS, expires * MILLIS).unwrap_or(0.0)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/average.rs"]
mod tests;

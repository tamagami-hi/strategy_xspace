use crate::archive::chain::columns::Side;
use crate::candles::chain::ChainFrame;
use crate::greeks::expiry_instant_ms;
use crate::tables::{RiskFreeRateRow, SessionRow, rate_in_force};
use crate::whatif::average::Moment;
use crate::whatif::clock::{Clock, NoClock, Past};
use crate::whatif::cut::{Cut, Prices, cut};
use crate::whatif::days::{Day, Index, TradingDays};
use crate::whatif::form::{After, Group, Key, Way};
use crate::whatif::rules::{Ahead, Reads};
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use std::collections::BTreeMap;

pub const JUDGED_WITHIN: f64 = 0.03;
pub const FIRST_START: u64 = 300;
const LAST_PART: u64 = 1800;
const PPB: f64 = 1e9;
const MILLIS: u64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, thiserror::Error)]
pub enum NoDay {
    #[error("no risk-free rate is in force on it")]
    NoRate,
    #[error("no session is in force on it or on its expiry")]
    NoSession,
    #[error("its expiry is not among the held trading days")]
    NoTradingDays,
    #[error("the index is held for less than half of its session")]
    ShortSession,
    #[error("the trading day before it is not held")]
    EveningNotHeld,
    #[error("India VIX near the close of the evening before is unknown")]
    NoVix,
    #[error(transparent)]
    Clock(#[from] NoClock),
}

impl NoDay {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoRate => "no_rate",
            Self::NoSession => "no_session",
            Self::NoTradingDays => "no_trading_days",
            Self::ShortSession => "short_session",
            Self::EveningNotHeld => "evening_not_held",
            Self::NoVix => "no_vix",
            Self::Clock(reason) => reason.name(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Known<'a> {
    pub index: Index,
    pub trading: &'a TradingDays,
    pub sessions: &'a [SessionRow],
    pub rates: &'a [RiskFreeRateRow],
    pub past: &'a Past,
    pub evenings: &'a BTreeMap<time::Date, f64>,
}

#[derive(Debug, Clone)]
pub struct Timed {
    pub hours: Hours,
    pub clock: Clock,
    rate: f64,
    expires: u64,
}

impl Timed {
    pub fn of(day: Day, known: &Known<'_>) -> Result<Self, NoDay> {
        let rate = rate_in_force(known.rates, day.date).ok_or(NoDay::NoRate)?;
        let hours = Hours::of(known.sessions, known.index, day.date).ok_or(NoDay::NoSession)?;
        let expires = expiry_instant_ms(day.expiry, known.index.exchange(), known.sessions)
            .ok_or(NoDay::NoSession)?
            / MILLIS;
        let days = known
            .trading
            .through(day.date, day.expiry)
            .ok_or(NoDay::NoTradingDays)?;
        Ok(Self {
            hours,
            clock: Clock::for_day(known.past, days, known.index, known.sessions)?,
            rate: rate.rate_ppb as f64 / PPB,
            expires,
        })
    }

    pub fn moment(&self, minutes: &Minutes, second: u64) -> Option<Moment> {
        Moment::at(&self.clock, minutes, (self.rate, self.expires), second)
    }
}

#[derive(Debug)]
pub struct Judged {
    pub day: Day,
    pub vix: f64,
    pub hours: Hours,
    pub minutes: Minutes,
    pub unread: Missed,
    timed: Timed,
    chain: BTreeMap<u64, Prices>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contract {
    pub side: Side,
    pub strike: f64,
    pub distance: f64,
    pub reads: Reads,
    pub real: f64,
}

#[derive(Debug)]
pub struct Pair<'a> {
    pub start: u64,
    pub key: Key,
    pub ahead: Ahead<'a>,
    pub makes: bool,
    pub contracts: Vec<Contract>,
}

pub type Missed = BTreeMap<String, u64>;

impl Judged {
    pub fn read(day: Day, frames: &[ChainFrame], known: &Known<'_>) -> Result<Self, NoDay> {
        let closes = |frame: &ChainFrame| frame.timestamp_ms / MILLIS + MINUTE;
        let chain = frames
            .iter()
            .map(|frame| (closes(frame), Prices::traded(frame)));
        Self::of(day, Minutes::of_chain(frames), chain.collect(), known)
    }

    pub fn of(
        day: Day,
        minutes: Minutes,
        chain: BTreeMap<u64, Prices>,
        known: &Known<'_>,
    ) -> Result<Self, NoDay> {
        let timed = Timed::of(day, known)?;
        let evening = known.trading.before(day.date);
        let evening = evening.ok_or(NoDay::EveningNotHeld)?;
        let vix = *known.evenings.get(&evening).ok_or(NoDay::NoVix)?;
        if !timed.hours.are_mostly_held(&minutes) {
            return Err(NoDay::ShortSession);
        }
        Ok(Self {
            day,
            vix,
            hours: timed.hours,
            minutes,
            unread: Missed::new(),
            timed,
            chain,
        })
    }

    pub fn moment(&self, second: u64) -> Option<Moment> {
        self.timed.moment(&self.minutes, second)
    }

    pub(super) fn prices(&self, second: u64) -> Option<&Prices> {
        self.chain.get(&second)
    }

    pub(super) fn timed(&self) -> &Timed {
        &self.timed
    }

    pub fn clock(&self) -> &Clock {
        &self.timed.clock
    }

    pub fn cut(&self, second: u64) -> Result<Cut, &'static str> {
        let prices = self.chain.get(&second).ok_or("no_frame")?;
        let moment = self.moment(second).ok_or("no_index")?;
        cut(prices, moment).map_err(|reason| reason.name())
    }

    pub fn starts(&self, every: u64) -> impl Iterator<Item = u64> {
        (self.hours.open + FIRST_START..self.hours.close).step_by(every as usize)
    }

    pub fn each_pair(
        &self,
        start_every: u64,
        missed: &mut Missed,
        mut each: impl FnMut(&Pair<'_>),
    ) {
        let mut miss = |what: &str, reason: &str| {
            *missed.entry(format!("{what}_{reason}")).or_default() += 1;
        };
        let close = self.hours.close;
        for start in self.starts(start_every) {
            let cut = match self.cut(start) {
                Ok(cut) => cut,
                Err(reason) => {
                    miss("start", reason);
                    continue;
                }
            };
            let then = &self.chain[&start];
            for after in After::ALL {
                let Some(end) = after.end(start, close) else {
                    continue;
                };
                let Some(prices) = self.chain.get(&end) else {
                    miss("end", "no_frame");
                    continue;
                };
                let Some(to) = self.moment(end) else {
                    miss("end", "no_index");
                    continue;
                };
                let ahead = Ahead::new(&cut, to);
                let (contracts, outside) = contracts(&cut, &ahead, then, prices);
                for _ in 0..outside {
                    miss("contract", "outside_the_smile");
                }
                each(&Pair {
                    start,
                    key: Key {
                        after,
                        group: Group::of(&self.day, self.timed.clock.settles(), start),
                        way: Way::of(cut.moment.index, to.index),
                    },
                    ahead,
                    makes: self.day.days_left > 0 || end + LAST_PART < self.timed.clock.settles(),
                    contracts,
                });
            }
        }
    }
}

pub(super) fn contracts(
    cut: &Cut,
    ahead: &Ahead<'_>,
    then: &Prices,
    now: &Prices,
) -> (Vec<Contract>, usize) {
    let settling = cut.moment.settling;
    let forward = settling.forward(cut.forward);
    let mut outside = 0;
    let mut held = Vec::new();
    for strike in &then.strikes {
        let side = match *strike < forward {
            true => Side::Put,
            false => Side::Call,
        };
        let traded = |prices: &Prices| prices.price(side, *strike);
        let (Some(_), Some(real)) = (traded(then), traded(now)) else {
            continue;
        };
        match ahead.reads(*strike) {
            None => outside += 1,
            Some(reads) => held.push(Contract {
                side,
                strike: *strike,
                distance: (strike / forward - 1.0).abs(),
                reads,
                real,
            }),
        }
    }
    (held, outside)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/judge.rs"]
mod tests;

use crate::archive::chain::columns::Side;
use crate::candles::chain::ChainFrame;
use crate::candles::read::Reading;
use crate::greeks::expiry_instant_ms;
use crate::tables::{RiskFreeRateRow, SessionRow, rate_in_force};
use crate::whatif::average::{Moment, years};
use crate::whatif::clock::{Clock, NoClock, Past};
use crate::whatif::cut::{Cut, Prices, cut};
use crate::whatif::days::{Day, Index, TradingDays};
use crate::whatif::form::{After, Group, Key, Way};
use crate::whatif::rules::{Ahead, Premiums, Reads};
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use std::collections::BTreeMap;
use time::Date;

pub const JUDGED_WITHIN: f64 = 0.03;
pub const FIRST_START: u64 = 300;
pub(super) const OUTSIDE: &str = "contract_outside_the_smile";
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

impl Known<'_> {
    pub fn vix_before(&self, date: time::Date) -> Result<f64, NoDay> {
        let evening = self.trading.before(date).ok_or(NoDay::EveningNotHeld)?;
        self.evenings.get(&evening).copied().ok_or(NoDay::NoVix)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Life {
    pub hours: Hours,
    pub rate: f64,
    pub expires: u64,
}

impl Life {
    pub fn of(
        day: Day,
        index: Index,
        sessions: &[SessionRow],
        rates: &[RiskFreeRateRow],
    ) -> Result<Self, NoDay> {
        let rate = rate_in_force(rates, day.date).ok_or(NoDay::NoRate)?;
        let hours = Hours::of(sessions, index, day.date).ok_or(NoDay::NoSession)?;
        let expires = expiry_instant_ms(day.expiry, index.exchange(), sessions);
        Ok(Self {
            hours,
            rate: rate.rate_ppb as f64 / PPB,
            expires: expires.ok_or(NoDay::NoSession)? / MILLIS,
        })
    }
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
        Self::as_known_on(day.date, day, known)
    }

    pub fn as_known_on(date: Date, day: Day, known: &Known<'_>) -> Result<Self, NoDay> {
        let life = Life::of(day, known.index, known.sessions, known.rates)?;
        let days = known
            .trading
            .through(day.date, day.expiry)
            .ok_or(NoDay::NoTradingDays)?;
        let kept = (known.index, known.sessions);
        Ok(Self {
            hours: life.hours,
            clock: Clock::with_numbers_of(date, known.past, days, kept)?,
            rate: life.rate,
            expires: life.expires,
        })
    }

    pub fn moment(&self, minutes: &Minutes, second: u64) -> Option<Moment> {
        Moment::at(&self.clock, minutes, (self.rate, self.expires), second)
    }

    pub fn years(&self, second: u64) -> f64 {
        years(second, self.expires)
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn standing(&self, cut: &Cut, second: u64) -> Moment {
        self.standing_at(cut, cut.moment.index, second)
    }

    pub fn standing_at(&self, cut: &Cut, index: f64, second: u64) -> Moment {
        let life = (self.rate, self.expires);
        let forward = cut.forward * (index / cut.moment.index);
        let there = Moment {
            index,
            ..cut.moment
        };
        Moment::standing(&self.clock, life, (there, forward), second)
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
    pub(super) knows_the_forwards: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contract {
    pub side: Side,
    pub strike: f64,
    pub distance: f64,
    pub reads: Reads,
    pub premiums: Premiums,
    pub real: f64,
}

#[derive(Debug)]
pub struct Pair<'a> {
    pub start: u64,
    pub minutes: f64,
    pub key: Key,
    pub ahead: Ahead<'a>,
    pub makes: bool,
    pub contracts: Vec<Contract>,
}

pub type Missed = BTreeMap<String, u64>;

pub fn add_missed(sums: &mut Missed, missed: &Missed) {
    for (reason, count) in missed {
        *sums.entry(reason.clone()).or_default() += count;
    }
}

pub(super) fn refused<F>(what: &str, reading: &Reading<F>) -> Missed {
    let refused = reading.refused.iter();
    refused
        .map(|(refusal, frames)| (format!("{what}_{}", refusal.name()), *frames))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Lost {
    outside: u64,
    untraded: u64,
    unlisted: u64,
}

impl Lost {
    pub(super) fn named(self) -> impl Iterator<Item = (&'static str, u64)> {
        let named = [
            (OUTSIDE, self.outside),
            ("contract_not_traded_at_the_end", self.untraded),
            ("contract_not_listed_at_the_end", self.unlisted),
        ];
        named.into_iter().filter(|(_, count)| *count > 0)
    }
}

fn traded(frames: &[ChainFrame]) -> BTreeMap<u64, Prices> {
    let closes = |frame: &ChainFrame| frame.timestamp_ms / MILLIS + MINUTE;
    let chain = frames.iter();
    let chain = chain.map(|frame| (closes(frame), Prices::traded(frame)));
    chain.collect()
}

impl Judged {
    pub fn read(day: Day, frames: &[ChainFrame], known: &Known<'_>) -> Result<Self, NoDay> {
        Self::of(day, Minutes::of_chain(frames), traded(frames), known)
    }

    pub fn standing(day: Day, frames: &[ChainFrame], stands: (Timed, f64)) -> Result<Self, NoDay> {
        Self::by(day, (Minutes::of_chain(frames), traded(frames)), stands)
    }

    pub fn of(
        day: Day,
        minutes: Minutes,
        chain: BTreeMap<u64, Prices>,
        known: &Known<'_>,
    ) -> Result<Self, NoDay> {
        let timed = Timed::of(day, known)?;
        Self::by(day, (minutes, chain), (timed, known.vix_before(day.date)?))
    }

    fn by(
        day: Day,
        (minutes, chain): (Minutes, BTreeMap<u64, Prices>),
        (timed, vix): (Timed, f64),
    ) -> Result<Self, NoDay> {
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
            knows_the_forwards: false,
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

    pub(super) fn is_before_the_average(&self, second: u64) -> bool {
        self.day.days_left > 0 || second + LAST_PART < self.timed.clock.settles()
    }

    pub fn cut(&self, second: u64) -> Result<Cut, &'static str> {
        let prices = self.chain.get(&second).ok_or("no_frame")?;
        let moment = self.moment(second).ok_or("no_index")?;
        cut(prices, moment).map_err(|reason| reason.name())
    }

    pub fn starts(&self, every: u64) -> impl Iterator<Item = u64> {
        (self.hours.open + FIRST_START..self.hours.close).step_by(every as usize)
    }

    pub fn each_pair(&self, start_every: u64, missed: &mut Missed, each: impl FnMut(&Pair<'_>)) {
        self.each_pair_from(self.starts(start_every), missed, each);
    }

    pub fn each_pair_from(
        &self,
        starts: impl Iterator<Item = u64>,
        missed: &mut Missed,
        mut each: impl FnMut(&Pair<'_>),
    ) {
        let mut miss = |reason: &str, count: u64| {
            *missed.entry(reason.to_string()).or_default() += count;
        };
        let close = self.hours.close;
        for start in starts {
            let cut = match self.cut(start) {
                Ok(cut) => cut,
                Err(reason) => {
                    miss(&format!("start_{reason}"), 1);
                    continue;
                }
            };
            let then = &self.chain[&start];
            for after in After::ALL {
                let Some(end) = after.end(start, close) else {
                    continue;
                };
                let Some(prices) = self.chain.get(&end) else {
                    miss("end_no_frame", 1);
                    continue;
                };
                let Some(to) = self.moment(end) else {
                    miss("end_no_index", 1);
                    continue;
                };
                let Some(ahead) = self.ahead(&cut, (end, to)) else {
                    miss("end_no_forward", 1);
                    continue;
                };
                let (contracts, lost) = contracts(&cut, &ahead, then, prices);
                for (reason, count) in lost.named() {
                    miss(reason, count);
                }
                each(&Pair {
                    start,
                    minutes: (end - start) as f64 / MINUTE as f64,
                    key: Key {
                        after,
                        group: Group::of(&self.day, self.timed.clock.settles(), start),
                        way: Way::of(cut.moment.index, to.index),
                    },
                    ahead,
                    makes: self.is_before_the_average(end),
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
) -> (Vec<Contract>, Lost) {
    let settling = cut.moment.settling;
    let forward = settling.forward(cut.forward);
    let mut lost = Lost::default();
    let mut held = Vec::new();
    let stretches = ahead.stretches();
    for strike in &then.strikes {
        let side = match *strike < forward {
            true => Side::Put,
            false => Side::Call,
        };
        if then.price(side, *strike).is_none() {
            continue;
        }
        let Some(real) = now.price(side, *strike) else {
            match now.lists(*strike) {
                true => lost.untraded += 1,
                false => lost.unlisted += 1,
            }
            continue;
        };
        match ahead.reads_by(*strike, &stretches) {
            None => lost.outside += 1,
            Some(reads) => held.push(Contract {
                side,
                strike: *strike,
                distance: (strike / forward - 1.0).abs(),
                reads,
                premiums: ahead.premiums(side, *strike),
                real,
            }),
        }
    }
    (held, lost)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/judge.rs"]
mod tests;

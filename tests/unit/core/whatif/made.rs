use crate::archive::chain::columns::Side;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::{Cell, PRESENT, VOLUME};
use crate::greeks::black76;
use crate::sweep::seeded::SplitMix64;
use crate::tables::RiskFreeRateRow;
use crate::whatif::average::{Moment, Settling};
use crate::whatif::clock::{Clock, LeastDays, Past};
use crate::whatif::days::tests::{calendar, closed};
use crate::whatif::days::{Day, Index, TradingDays};
use crate::whatif::judge::Known;
use crate::whatif::past_day::{NightKind, PastDay};
use crate::whatif::rules::SLOPE;
use crate::whatif::spot::tests::sessions;
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use std::collections::{BTreeMap, BTreeSet};
use time::macros::date;
use time::{Date, Weekday};

pub(crate) const RATE: f64 = 0.06;
const LEVEL: f64 = 25_000.0;
const STEP: f64 = 50.0;
const TICK: f64 = 0.05;
const MINUTES: u64 = 375;
const TILT: f64 = -0.06;
const BEND: f64 = 1.5;
const PAISE: f64 = 100.0;
const TURNS: u64 = 200;
const WIDE: f64 = 1.732_050_808;
const STRIKES_MOVED: [i32; 4] = [0, 1, -1, 2];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Truth {
    Height { fall: f64, rise: f64 },
    Blend { fall: f64, rise: f64 },
    Slope { fall: f64, rise: f64 },
    Moves,
}

#[derive(Debug, Clone)]
pub(crate) struct Market {
    pub truth: Truth,
    pub dates: Vec<Date>,
    pub strikes_a_side: i32,
    pub noise: f64,
    pub untraded_in: u64,
    pub delay: u64,
    pub seed: u64,
    pub list_moves: i32,
    pub morning: f64,
    pub uneven: f64,
    pub height: f64,
    pub kept: f64,
    pub drift: f64,
    pub tilt: f64,
    pub tilt_swing: f64,
    pub back: f64,
    pub cools: f64,
    pub bend: f64,
    pub bends: f64,
    pub strike_noise: f64,
}

pub(crate) fn weekdays(from: Date, count: usize) -> Vec<Date> {
    std::iter::successors(Some(from), |date| date.next_day())
        .filter(is_a_weekday)
        .take(count)
        .collect()
}

fn is_a_weekday(date: &Date) -> bool {
    !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
}

impl Market {
    pub(crate) fn of(truth: Truth, dates: Vec<Date>) -> Self {
        Self {
            truth,
            dates,
            strikes_a_side: 16,
            noise: 0.002,
            untraded_in: 12,
            delay: 0,
            seed: 7,
            list_moves: 1,
            morning: 1.0,
            uneven: 0.0,
            height: 0.0085,
            kept: 0.0,
            drift: 0.0,
            tilt: TILT,
            tilt_swing: 0.0,
            back: 0.0,
            cools: 0.0,
            bend: BEND,
            bends: 0.0,
            strike_noise: 0.0,
        }
    }

    pub(crate) fn strikes(&self, date: Date) -> Vec<f64> {
        let moved = self.list_moves * STRIKES_MOVED[self.at(date) % STRIKES_MOVED.len()];
        (-self.strikes_a_side..=self.strikes_a_side)
            .map(|at| LEVEL + f64::from(at + moved) * STEP)
            .collect()
    }

    pub(crate) fn days(&self) -> Vec<Day> {
        self.dates
            .iter()
            .enumerate()
            .filter(|(at, _)| at + 1 < self.dates.len() || at % 2 == 1)
            .map(|(at, date)| Day {
                date: *date,
                expiry: self.dates[at | 1],
                days_left: 1 - at % 2,
            })
            .collect()
    }

    pub(crate) fn trading(&self) -> TradingDays {
        let held: Vec<Date> = std::iter::once(self.evening_before())
            .chain(self.dates.clone())
            .collect();
        let closed = closed(&held);
        TradingDays::held(&calendar(&held), Index::Nifty.exchange(), &closed)
    }

    fn evening_before(&self) -> Date {
        std::iter::successors(self.dates[0].previous_day(), |date| date.previous_day())
            .find(is_a_weekday)
            .expect("a weekday before it")
    }

    fn at(&self, date: Date) -> usize {
        self.dates
            .binary_search(&date)
            .expect("a day of the market")
    }

    pub(crate) fn falls(&self, date: Date) -> bool {
        matches!(self.at(date) % 4, 0 | 3)
    }

    fn vix(&self, at: usize) -> f64 {
        12.0 + (at * 7 % 5) as f64
    }

    pub(crate) fn evenings(&self) -> BTreeMap<Date, f64> {
        let before = std::iter::once((self.evening_before(), 13.0));
        let held = self.dates.iter().enumerate();
        before
            .chain(held.map(|(at, date)| (*date, self.vix(at))))
            .collect()
    }

    pub(crate) fn past(&self) -> Past {
        self.past_of(vec![Some(0.0008); 75])
    }

    pub(crate) fn past_of(&self, slots: Vec<Option<f64>>) -> Past {
        let kinds = NightKind::ALL.into_iter().cycle();
        let days = weekdays(date!(2010 - 01 - 04), 9).into_iter().zip(kinds);
        let rows = days.map(|(date, kind)| PastDay {
            date,
            vix: 10.0,
            night: Some((kind, 0.0035)),
            slots: slots.clone(),
            averaging_opens: Vec::new(),
            auction: Some(0.0014),
        });
        let least = LeastDays {
            usual: 5,
            scored: 250,
            auctions: 5,
            nights: 3,
        };
        Past::new(rows.collect(), least)
    }

    fn level(&self, date: Date, minute: u64) -> f64 {
        let slow = 0.000_005 * minute as f64;
        let within = |from: u64| minute.saturating_sub(from).min(60) as f64;
        let quick = 0.000_17 * (within(100) - self.back * within(TURNS));
        let way = match self.falls(date) {
            true => -1.0,
            false => 1.0,
        };
        let pace = 1.0 + self.uneven * [0.0, 1.0, -1.0, 0.5, -0.5][self.at(date) / 4 % 5];
        (LEVEL * (way * pace * (slow + quick)).exp() * PAISE).round() / PAISE
    }

    pub(crate) fn index(&self, date: Date) -> Minutes {
        let open = Hours::of(&sessions(), Index::Nifty, date).unwrap().open;
        Minutes::made(
            [(open, LEVEL)],
            (1..=MINUTES).map(|minute| (open + minute * MINUTE, self.level(date, minute))),
        )
    }

    pub(crate) fn frames(&self, day: &Day) -> Vec<ChainFrame> {
        let hours = Hours::of(&sessions(), Index::Nifty, day.date).unwrap();
        let trading = self.trading();
        let days = trading.through(day.date, day.expiry).unwrap();
        let clock = Clock::for_day(&self.past(), days, Index::Nifty, &sessions()).unwrap();
        let expires = clock.settles();
        let mornings = BTreeSet::from([day.date, day.expiry])
            .into_iter()
            .map(|date| {
                let open = Hours::of(&sessions(), Index::Nifty, date).unwrap().open;
                (open, open + 125 * MINUTE)
            });
        let mornings: Vec<(u64, u64)> = mornings.collect();
        let index = self.index(day.date);
        let mut dice = SplitMix64::new(self.seed ^ self.at(day.date) as u64);
        let swing = match self.at(day.date) / 2 % 3 {
            0 => 1.0 + self.tilt_swing,
            1 => 1.0 - self.tilt_swing,
            _ => 1.0,
        };
        let tilt = self.tilt * swing;
        let strikes = self.strikes(day.date);
        let (mut height, mut stood) = (self.height, 0.0);
        let mut steeper: f64 = 1.0;
        let mut left_before = None;
        let mut opened = None;
        let mut lifts: Vec<f64> = Vec::new();
        let mut before: Option<ChainFrame> = None;
        let mut frames = Vec::new();
        for minute in 1..=MINUTES {
            let second = hours.open + minute * MINUTE;
            let ours = Moment::at(&clock, &index, (RATE, expires), second).unwrap();
            let still = mornings
                .iter()
                .map(|(open, ends)| clock.left(second.max(*open)) - clock.left(second.max(*ends)));
            let moment = Moment {
                tau: ours.tau - (1.0 - self.morning) * still.sum::<f64>(),
                ..ours
            };
            let from = match minute {
                1 => LEVEL,
                _ => self.level(day.date, minute - 1),
            };
            let movement = (moment.index / from).ln();
            let (fall, rise) = match self.truth {
                Truth::Moves => (0.0, 0.0),
                Truth::Height { fall, rise }
                | Truth::Blend { fall, rise }
                | Truth::Slope { fall, rise } => (fall, rise),
            };
            let dial = if movement < 0.0 { fall } else { rise };
            let root = moment.tau.max(1e-9).sqrt();
            let slope = match self.truth {
                Truth::Height { .. } => tilt,
                Truth::Slope { .. } => -SLOPE,
                Truth::Blend { .. } | Truth::Moves => 0.0,
            };
            if matches!(self.truth, Truth::Blend { .. }) {
                stood += dial * movement;
            }
            lifts.push(dial * slope * movement / root);
            if let Some(lift) = lifts.len().checked_sub(1 + self.delay as usize) {
                height += lifts[lift];
            }
            if moment.tau > 0.0 {
                let left_then = left_before.replace(moment.tau).unwrap_or(moment.tau);
                let grown = (left_then / moment.tau).powf(self.bends);
                height -= (grown - 1.0) * self.bend * steeper * height * height;
                steeper *= grown;
            }
            let passed = *opened.get_or_insert(moment.tau) - moment.tau;
            let cooled = self.cools * minute.saturating_sub(TURNS) as f64 / 60.0;
            let grown = (self.drift * passed - cooled).exp();
            let own = 1.0 + self.noise * (dice.below(2_001) as f64 / 1_000.0 - 1.0);
            let smile = |x: f64| {
                let place = (x + stood / root) * root.powf(self.kept);
                let leans = tilt * steeper.sqrt() * place;
                let bends = self.bend * steeper * place * place;
                (grown * (height * own + leans + bends)).max(0.002)
            };
            let mut side = |side: Side| -> Vec<Cell> {
                strikes
                    .iter()
                    .map(|strike| {
                        let traded = dice.below(self.untraded_in.max(1)) > 0;
                        let own = match self.strike_noise > 0.0 {
                            true => {
                                1.0 + self.strike_noise
                                    * WIDE
                                    * (dice.below(2_001) as f64 / 1_000.0 - 1.0)
                            }
                            false => 1.0,
                        };
                        cell(worth(side, *strike, moment, |x| own * smile(x)), traded)
                    })
                    .collect()
            };
            let (calls, puts) = (side(Side::Call), side(Side::Put));
            let stale = |now: Vec<Cell>, then: Option<&Vec<Cell>>| -> Vec<Cell> {
                now.into_iter()
                    .enumerate()
                    .map(|(at, cell)| match (cell.volume, then) {
                        (0, Some(then)) => Cell {
                            volume: 0,
                            ..then[at]
                        },
                        _ => cell,
                    })
                    .collect()
            };
            let frame = ChainFrame {
                timestamp_ms: (second - MINUTE) * 1000,
                sequence: minute,
                spot: spot(moment.index),
                vix: spot(self.vix(self.at(day.date))),
                strikes: strikes.iter().map(|k| (k * PAISE) as i64).collect(),
                calls: stale(calls, before.as_ref().map(|frame| &frame.calls)),
                puts: stale(puts, before.as_ref().map(|frame| &frame.puts)),
            };
            before = Some(frame.clone());
            frames.push(frame);
        }
        frames
    }
}

fn worth(side: Side, strike: f64, moment: Moment, smile: impl Fn(f64) -> f64) -> f64 {
    let sign = match side {
        Side::Call => 1.0,
        Side::Put => -1.0,
    };
    let (share, forward, rest) = match moment.settling {
        Settling::Whole => (1.0, moment.index, strike),
        Settling::Part { left, mean } if left <= 0.0 => {
            return (sign * (mean - strike)).max(0.0);
        }
        Settling::Part { left, mean } => {
            (left, moment.index, (strike - (1.0 - left) * mean) / left)
        }
    };
    if rest <= 0.0 || moment.tau <= 0.0 {
        return share * (sign * (forward - rest)).max(0.0);
    }
    let sigma = smile((rest / forward).ln() / moment.tau.sqrt());
    let yearly = sigma * (moment.tau / moment.years).sqrt();
    share
        * black76(side, forward, rest, moment.years, moment.rate, yearly)
            .unwrap()
            .price
}

fn cell(price: f64, traded: bool) -> Cell {
    let paise = ((price / TICK).round() * TICK * PAISE).round() as i64;
    Cell {
        flags: PRESENT | VOLUME,
        open: paise,
        high: paise,
        low: paise,
        close: paise,
        volume: if traded { 750 } else { 0 },
        ..Cell::default()
    }
}

fn spot(price: f64) -> Cell {
    let paise = (price * PAISE).round() as i64;
    Cell {
        flags: PRESENT,
        open: paise,
        high: paise,
        low: paise,
        close: paise,
        ..Cell::default()
    }
}

pub(crate) struct Held {
    pub market: Market,
    pub trading: TradingDays,
    pub past: Past,
    pub evenings: BTreeMap<Date, f64>,
    pub sessions: Vec<crate::tables::SessionRow>,
    pub rates: Vec<RiskFreeRateRow>,
}

impl Held {
    pub(crate) fn of(market: Market) -> Self {
        Self {
            trading: market.trading(),
            past: market.past(),
            evenings: market.evenings(),
            sessions: sessions(),
            rates: vec![RiskFreeRateRow {
                id: 1,
                effective_from: date!(2010 - 01 - 01),
                rate_ppb: (RATE * 1e9) as i64,
            }],
            market,
        }
    }

    pub(crate) fn known(&self) -> Known<'_> {
        Known {
            index: Index::Nifty,
            trading: &self.trading,
            sessions: &self.sessions,
            rates: &self.rates,
            past: &self.past,
            evenings: &self.evenings,
        }
    }
}

use crate::archive::chain::columns::Side;
use crate::live::cutting::{Cutting, HEARD_WITHIN};
use crate::live::day::DayOf;
use crate::live::minute::{Minute, Source};
use crate::live::quotes::{Quote, Quotes};
use crate::live::rows::{Cell, Newest, Row};
use std::collections::BTreeMap;
use std::sync::Arc;

const MILLIS: u64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct When {
    pub at: u64,
    pub second: u64,
    pub is_fresh: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Pair {
    listed: [bool; 2],
    heard: [Option<Cell>; 2],
    at: [Option<u64>; 2],
}

impl Pair {
    fn is_heard(&self) -> bool {
        let mut sides = self.listed.iter().zip(&self.heard);
        self.listed.contains(&true) && sides.all(|(listed, heard)| !listed || heard.is_some())
    }

    fn quote(&self, side: Side) -> Option<Quote> {
        let side = side as usize;
        self.listed[side].then(|| Quote {
            last: self.heard[side].and_then(|cell| cell.traded()),
            heard: self.at[side],
        })
    }
}

pub struct Keeper {
    of: DayOf,
    spot: Option<i64>,
    vix: Option<i64>,
    pairs: BTreeMap<i64, Pair>,
    axis: Arc<[i64]>,
    index_heard_in: Option<u64>,
    legs_heard_in: Option<u64>,
    heard_in: Option<u64>,
    turned: Option<u64>,
    cutting: Cutting,
}

fn known(paise: i64) -> Option<i64> {
    (paise > 0).then_some(paise)
}

impl Keeper {
    pub fn of(of: DayOf) -> Self {
        Self {
            of,
            spot: None,
            vix: None,
            pairs: BTreeMap::new(),
            axis: Arc::new([]),
            index_heard_in: None,
            legs_heard_in: None,
            heard_in: None,
            turned: None,
            cutting: Cutting::of(Source::Line),
        }
    }

    pub fn day(&self) -> &DayOf {
        &self.of
    }

    pub fn join(&mut self, strike: i64, listed: [bool; 2], second: u64) {
        self.turn(second);
        self.pairs.entry(strike).or_default().listed = listed;
    }

    pub fn leave(&mut self, strike: i64, second: u64) {
        self.turn(second);
        self.pairs.remove(&strike);
    }

    pub fn hear_index(&mut self, last: i64, when: When) {
        self.turn(when.second);
        self.spot = known(last);
        if when.is_fresh {
            self.index_heard_in = Some(when.second);
        }
    }

    pub fn hear_vix(&mut self, last: i64, when: When) {
        self.turn(when.second);
        self.vix = known(last);
    }

    pub fn hear_leg(&mut self, (strike, side): (i64, Side), cell: (i64, u64), when: When) {
        self.turn(when.second);
        if let Some(pair) = self.pairs.get_mut(&strike) {
            let (last, volume) = (known(cell.0), cell.1);
            pair.heard[side as usize] = Some(Cell { last, volume });
            pair.at[side as usize] = Some(when.at);
            if when.is_fresh {
                self.heard_in = Some(when.second);
                self.legs_heard_in = Some(when.second);
            }
        }
    }

    fn row(&mut self, second: u64) -> Row {
        let heard = self.pairs.iter().filter(|(_, pair)| pair.is_heard());
        let side = |side: Side| {
            let cells = heard.clone();
            cells
                .map(|(_, pair)| pair.heard[side as usize].unwrap_or_default())
                .collect()
        };
        let (calls, puts) = (side(Side::Call), side(Side::Put));
        let strikes = heard.map(|(strike, _)| *strike);
        if !strikes.clone().eq(self.axis.iter().copied()) {
            self.axis = strikes.collect();
        }
        let is_of_now = |heard: u64| second - heard <= HEARD_WITHIN;
        let spot = self
            .spot
            .filter(|_| self.index_heard_in.is_some_and(is_of_now));
        Row {
            timestamp_ms: second * MILLIS,
            spot,
            vix: self.vix,
            strikes: Arc::clone(&self.axis),
            calls,
            puts,
        }
    }

    fn reached_the_open(&self, now: u64) -> bool {
        let before = self.turned.filter(|turned| *turned < self.of.open);
        self.spot.is_some() && before.is_some() && now >= self.of.open
    }

    pub fn turn(&mut self, now: u64) {
        if self.reached_the_open(now) {
            self.heard_in = Some(self.of.open - 1);
        }
        self.turned = Some(now);
        if let Some(heard) = self.heard_in.filter(|heard| *heard < now) {
            self.heard_in = None;
            let second = heard + 1;
            if self.cutting.wants(&self.of, second) {
                let row = self.row(second);
                self.cutting.take(&self.of, (row.timestamp_ms, 0, 0), row);
            }
        }
        self.cutting.cut_what_is_over(&self.of, now);
    }

    pub fn newest(&self) -> Option<Newest> {
        self.cutting.newest()
    }

    pub fn quotes(&self) -> Option<Quotes> {
        let second = self.index_heard_in.max(self.legs_heard_in)? + 1;
        let index_in = self.index_heard_in;
        let is_of_then = index_in.is_some_and(|heard| second - heard <= HEARD_WITHIN);
        let sides = |pair: &Pair| [Side::Call, Side::Put].map(|side| pair.quote(side));
        let pairs = self.pairs.iter();
        Some(Quotes {
            expiry: self.of.expiry,
            second,
            index: self.spot.filter(|_| is_of_then),
            vix: self.vix,
            strikes: pairs.map(|(strike, pair)| (*strike, sides(pair))).collect(),
        })
    }

    pub fn gives(&self, now: u64) -> bool {
        let is_of_now = |heard: u64| now.saturating_sub(heard) <= HEARD_WITHIN;
        let heard = [self.index_heard_in, self.legs_heard_in];
        let mut pairs = self.pairs.values();
        self.spot.is_some()
            && heard.iter().all(|heard| heard.is_some_and(is_of_now))
            && pairs.any(Pair::is_heard)
    }

    pub fn made(&mut self) -> Vec<Minute> {
        self.cutting.made()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/keeper.rs"]
pub(crate) mod tests;

use crate::jobs::hold::at_ist;
use crate::live::desk::Live;
use crate::live::hours::Hours;
use crate::live::standing::From;
use ssp_core::archive::chain::columns::Side;
use ssp_core::archive::layout::Underlying;
use ssp_core::live::around::{Around, instruments};
use ssp_core::live::day::DayOf;
use ssp_core::live::keeper::{Keeper, When};
use ssp_core::live::lists::{ListError, Listed, Lists};
use ssp_core::live::packet::Heard;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use time::Time;

pub const MOST_INSTRUMENTS: usize = 2_900;
pub const INDICES: [&str; 6] = [
    "NIFTY",
    "BANKNIFTY",
    "FINNIFTY",
    "MIDCPNIFTY",
    "SENSEX",
    "BANKEX",
];
const SIDES: [Side; 2] = [Side::Call, Side::Put];
const TOO_MANY: &str = "too_many_instruments";
const NOT_LISTED: &str = "not_listed";
const DAY: u64 = 86_400;
const OLDEST: u64 = 10;
const AHEAD: u64 = 5;

#[derive(Debug, Clone, Copy)]
enum What {
    Vix,
    Index(Underlying),
    Leg(Underlying, i64, Side),
}

struct Kept {
    listed: Listed,
    around: Around,
    keeper: Keeper,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Asks {
    pub subscribe: Vec<u32>,
    pub unsubscribe: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    Price,
    Old,
    Nothing,
}

pub struct Book {
    live: Arc<Live>,
    lists: Lists,
    hours: BTreeMap<Underlying, Hours>,
    what: BTreeMap<u32, What>,
    money: BTreeMap<Underlying, i64>,
    vix: Option<i64>,
    began: u64,
    kept: BTreeMap<Underlying, Kept>,
    refused: BTreeSet<Underlying>,
    asks: Asks,
}

fn unix(at: time::OffsetDateTime) -> u64 {
    at.unix_timestamp().try_into().unwrap_or(0)
}

impl Book {
    pub fn of(live: Arc<Live>, lists: Lists, hours: BTreeMap<Underlying, Hours>) -> Self {
        let index = |underlying: &Underlying| {
            let token = lists.index(underlying.name()).ok()?;
            Some((token, What::Index(*underlying)))
        };
        let days = hours
            .values()
            .map(|hours| at_ist(hours.date, Time::MIDNIGHT));
        let began = days.min().map_or(0, unix);
        let mut what: BTreeMap<u32, What> = hours.keys().filter_map(index).collect();
        what.extend(lists.vix().ok().map(|token| (token, What::Vix)));
        Self {
            live,
            lists,
            hours,
            what,
            money: BTreeMap::new(),
            vix: None,
            began,
            kept: BTreeMap::new(),
            refused: BTreeSet::new(),
            asks: Asks::default(),
        }
    }

    pub fn tokens(&self) -> Vec<u32> {
        self.what.keys().copied().collect()
    }

    pub fn has_legs(&self) -> bool {
        self.kept
            .values()
            .any(|kept| !kept.around.held().is_empty())
    }

    pub fn asks(&mut self) -> Asks {
        std::mem::take(&mut self.asks)
    }

    fn keep(&mut self, underlying: Underlying, second: u64) -> Result<(), ListError> {
        let Some(hours) = self.hours.get(&underlying) else {
            return Err(ListError::NoIndex(underlying.name().to_string()));
        };
        let listed = self.lists.of(underlying.name(), hours.date)?;
        let mut keeper = Keeper::of(DayOf {
            underlying,
            date: hours.date,
            expiry: listed.expiry,
            open: unix(hours.open),
            close: unix(hours.close),
        });
        let when = When {
            at: second,
            second,
            is_fresh: false,
        };
        if let Some(vix) = self.vix {
            keeper.hear_vix(vix, when);
        }
        let around = Around::default();
        let kept = Kept {
            listed,
            around,
            keeper,
        };
        self.kept.insert(underlying, kept);
        if let Some(money) = self.money.get(&underlying).copied() {
            self.follow(underlying, money, second);
        }
        Ok(())
    }

    pub fn keep_what_is_turned_on(&mut self, second: u64) {
        for underlying in self.live.turned_on() {
            if self.kept.contains_key(&underlying) || self.refused.contains(&underlying) {
                continue;
            }
            if let Err(error) = self.keep(underlying, second) {
                tracing::warn!("live: {} has no line: {error}", underlying.name());
                self.live.warn(NOT_LISTED, underlying.name());
                self.refused.insert(underlying);
            }
        }
    }

    fn follow(&mut self, underlying: Underlying, money: i64, second: u64) {
        let of_others = |kept: (&Underlying, &Kept)| match *kept.0 == underlying {
            true => 0,
            false => instruments(&kept.1.listed.strikes, kept.1.around.held()),
        };
        let others: usize = self.kept.iter().map(of_others).sum();
        let room = MOST_INSTRUMENTS.saturating_sub(self.hours.len() + 1 + others);
        let Some(kept) = self.kept.get_mut(&underlying) else {
            return;
        };
        let change = match kept.around.follow(&kept.listed.strikes, money, room) {
            Ok(change) => change,
            Err(error) => {
                if self.live.warn(TOO_MANY, underlying.name()) {
                    tracing::warn!("live: {}: {error}", underlying.name());
                }
                return;
            }
        };
        let tokens = |strike: &i64| kept.listed.strikes.get(strike).copied().unwrap_or_default();
        for strike in &change.left {
            kept.keeper.leave(*strike, second);
            for token in tokens(strike).into_iter().flatten() {
                self.what.remove(&token);
                self.asks.unsubscribe.push(token);
            }
        }
        for strike in &change.joined {
            let pair = tokens(strike);
            kept.keeper
                .join(*strike, pair.map(|token| token.is_some()), second);
            for (side, token) in SIDES.into_iter().zip(pair) {
                let Some(token) = token else { continue };
                self.what
                    .insert(token, What::Leg(underlying, *strike, side));
                self.asks.subscribe.push(token);
            }
        }
    }

    pub fn hear(&mut self, heard: Heard, second: u64) -> Told {
        let (token, at) = (heard.token(), heard.at());
        let when = When {
            at: at.min(second),
            second,
            is_fresh: at + OLDEST >= second && at <= second + AHEAD,
        };
        let is_of_today = (self.began..self.began + DAY).contains(&at);
        let Some(what) = self.what.get(&token).copied() else {
            return Told::Nothing;
        };
        let is_a_leg = matches!(what, What::Leg(..));
        match (what, heard) {
            (What::Vix, Heard::Index { last, .. }) if is_of_today => {
                self.vix = Some(last);
                let keepers = self.kept.values_mut();
                keepers.for_each(|kept| kept.keeper.hear_vix(last, when));
            }
            (What::Index(underlying), Heard::Index { last, close, .. }) => {
                if let Some(kept) = self.kept.get_mut(&underlying)
                    && is_of_today
                {
                    kept.keeper.hear_index(last, when);
                }
                if let Some(money) = [last, close].into_iter().find(|price| *price > 0) {
                    self.money.insert(underlying, money);
                    self.follow(underlying, money, second);
                }
            }
            (What::Leg(underlying, strike, side), Heard::Leg { last, volume, .. }) => {
                let cell = if is_of_today { (last, volume) } else { (0, 0) };
                if let Some(kept) = self.kept.get_mut(&underlying) {
                    kept.keeper.hear_leg((strike, side), cell, when);
                }
            }
            _ => {}
        }
        match when.is_fresh {
            true if is_a_leg || !self.has_legs() => Told::Price,
            true => Told::Nothing,
            false => Told::Old,
        }
    }

    pub fn gives(&self, second: u64) -> bool {
        let mut kept = self.kept.values();
        !self.has_legs() || kept.any(|kept| kept.keeper.gives(second))
    }

    pub fn turn(&mut self, second: u64) {
        for (underlying, kept) in &mut self.kept {
            kept.keeper.turn(second);
            self.live.reach(*underlying, kept.keeper.newest());
            self.live
                .quote(*underlying, From::Line, kept.keeper.quotes());
            self.live.give(*underlying, kept.keeper.gives(second));
            let made = kept.keeper.made();
            if !made.is_empty() {
                self.live.hand(*kept.keeper.day(), made);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/line.rs"]
mod tests;

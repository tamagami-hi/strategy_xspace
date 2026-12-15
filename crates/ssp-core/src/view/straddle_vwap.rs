use crate::archive::chain::columns::{Column, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::clock::unix_second;
use crate::view::atm::atm_of;
use crate::view::bars::BAR_ORIGIN;
use crate::view::straddle::straddle_at;
use crate::view::vwap::{Legs, MinuteVwap, Stamp, stamp_by};
use crate::view::{Holds, View};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StraddleOf {
    Atm,
    Strike(i64),
}

type Leg = (i64, Side);

const SIDES: [Side; 2] = [Side::Call, Side::Put];
const VOLUME: Column = Column::Quantity(QuantityField::Volume);

pub fn atm_strike(day: &DayColumns, frame: usize) -> Option<i64> {
    let strikes = day.strikes(frame);
    atm_of(strikes, day.spot(frame)?)
        .ok()
        .map(|position| strikes[position])
}

fn priced(day: &DayColumns, of: StraddleOf) -> Vec<Option<i64>> {
    (0..day.len())
        .map(|frame| match of {
            StraddleOf::Atm => atm_strike(day, frame),
            StraddleOf::Strike(strike) => Some(strike),
        })
        .collect()
}

fn weigh(vwap: &mut MinuteVwap<Leg>, day: &DayColumns, frame: usize, weighed: &BTreeSet<i64>) {
    let second = day.second(frame);
    let strikes = day.strikes(frame);
    for strike in weighed {
        let Ok(position) = strikes.binary_search(strike) else {
            continue;
        };
        for side in SIDES {
            let volume = day.quantity(frame, side, QuantityField::Volume, position);
            vwap.volume(second, (*strike, side), volume);
        }
    }
}

fn price_at(day: &DayColumns, frame: usize, strike: i64) -> Option<i64> {
    let position = day.strikes(frame).binary_search(&strike).ok()?;
    straddle_at(day, frame, position)
}

pub fn straddle_stamps(day: &DayColumns, of: StraddleOf) -> Vec<Stamp> {
    let priced = priced(day, of);
    let weighed: BTreeSet<i64> = priced.iter().flatten().copied().collect();
    let mut vwap = MinuteVwap::from(unix_second(day.date(), BAR_ORIGIN));
    let mut stamps = Vec::new();
    for (frame, strike) in priced.iter().enumerate() {
        let second = day.second(frame);
        stamps.extend(vwap.reach(second));
        weigh(&mut vwap, day, frame, &weighed);
        let price = strike.and_then(|strike| Some((strike, price_at(day, frame, strike)?)));
        if let Some((strike, price)) = price {
            let legs = Legs::Pair((strike, Side::Call), (strike, Side::Put));
            vwap.price(second, price, legs);
        }
    }
    stamps.extend(vwap.reach(u64::MAX));
    stamps
}

pub fn straddle_vwap_line(day: &DayColumns, of: StraddleOf) -> Vec<Option<f64>> {
    let stamps = straddle_stamps(day, of);
    (0..day.len())
        .map(|frame| stamp_by(&stamps, day.second(frame)))
        .collect()
}

impl<D: Holds> View<'_, D> {
    pub fn track_straddle_vwap(&mut self, of: StraddleOf) {
        let date = self.days.date();
        self.straddle_vwaps.retain(|(held, _, _)| *held == date);
        if self.straddle_vwaps.iter().any(|(_, held, _)| *held == of) {
            return;
        }
        let stamps = match (self.days.candle_minutes(), self.days.chain()) {
            (Some(minutes), _) => minutes.straddle_stamps(of),
            (None, Some(day)) if day.holds(VOLUME) => straddle_stamps(day, of),
            _ => Vec::new(),
        };
        self.straddle_vwaps.push((date, of, stamps));
    }

    pub fn straddle_vwap_by(&self, of: StraddleOf, second: u64) -> Option<f64> {
        if second > self.now? {
            return None;
        }
        let date = self.days.date();
        let found = self
            .straddle_vwaps
            .iter()
            .find(|(day, held, _)| *day == date && *held == of);
        let (_, _, stamps) = found?;
        stamp_by(stamps, second)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/straddle_vwap.rs"]
mod tests;

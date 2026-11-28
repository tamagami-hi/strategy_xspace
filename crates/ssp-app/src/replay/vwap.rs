use crate::replay::grid::MILLIS;
use crate::replay::series::{Refused, atm_at, held_strike};
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{PriceField, QuantityField, Side};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::clock::unix_second;
use ssp_core::view::bars::BAR_ORIGIN;
use ssp_core::view::vwap::{Legs, MinuteVwap};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VwapAsked {
    Straddle { strike: i64 },
    AtmStraddle,
}

type Leg = (i64, Side);

const SIDES: [Side; 2] = [Side::Call, Side::Put];

pub fn vwap_asked(
    day: &DayColumns,
    of: &str,
    strike: Option<i64>,
) -> Option<Result<VwapAsked, Refused>> {
    match of {
        "straddle_vwap" => {
            Some(held_strike(day, strike).map(|strike| VwapAsked::Straddle { strike }))
        }
        "atm_straddle_vwap" => Some(Ok(VwapAsked::AtmStraddle)),
        _ => None,
    }
}

fn straddle_price(day: &DayColumns, frame: usize, position: usize) -> Option<i64> {
    let call = day.price(frame, Side::Call, PriceField::Ltp, position)?;
    call.checked_add(day.price(frame, Side::Put, PriceField::Ltp, position)?)
}

struct Walk<'d> {
    day: &'d DayColumns,
    weighed: BTreeSet<i64>,
    vwap: MinuteVwap<Leg>,
}

impl Walk<'_> {
    fn read(&mut self, frame: usize, priced: Option<i64>) -> Option<f64> {
        let second = self.day.second(frame);
        self.vwap.reach(second);
        let strikes = self.day.strikes(frame);
        for strike in &self.weighed {
            let Ok(position) = strikes.binary_search(strike) else {
                continue;
            };
            for side in SIDES {
                let volume = self
                    .day
                    .quantity(frame, side, QuantityField::Volume, position);
                self.vwap.volume(second, (*strike, side), volume);
            }
        }
        let position =
            priced.and_then(|strike| Some((strike, strikes.binary_search(&strike).ok()?)));
        let price =
            position.and_then(|(strike, at)| Some((strike, straddle_price(self.day, frame, at)?)));
        if let Some((strike, price)) = price {
            let legs = Legs::Pair((strike, Side::Call), (strike, Side::Put));
            self.vwap.price(second, price, legs);
        }
        self.vwap.stamp()
    }
}

fn walked(day: &DayColumns, priced: &[Option<i64>]) -> Vec<Option<f64>> {
    let mut walk = Walk {
        day,
        weighed: priced.iter().flatten().copied().collect(),
        vwap: MinuteVwap::from(unix_second(day.date(), BAR_ORIGIN)),
    };
    (0..day.len())
        .map(|frame| walk.read(frame, priced[frame]))
        .collect()
}

pub fn vwap_view(day: &DayColumns, asked: VwapAsked) -> Value {
    if day.is_empty() {
        return json!({ "from_ts": null, "after": [], "value": [] });
    }
    let frames = 0..day.len();
    let priced: Vec<Option<i64>> = match asked {
        VwapAsked::Straddle { strike } => vec![Some(strike); day.len()],
        VwapAsked::AtmStraddle => frames.clone().map(|frame| atm_at(day, frame)).collect(),
    };
    let first = day.second(0);
    let after: Vec<u64> = frames.map(|frame| day.second(frame) - first).collect();
    let value = walked(day, &priced);
    json!({ "from_ts": first * MILLIS, "after": after, "value": value })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/vwap.rs"]
mod tests;

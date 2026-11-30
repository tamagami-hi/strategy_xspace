use crate::replay::grid::MILLIS;
use crate::replay::series::{Refused, held_strike};
use serde_json::{Value, json};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::view::straddle_vwap::{StraddleOf, straddle_vwap_line};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VwapAsked {
    Straddle { strike: i64 },
    AtmStraddle,
}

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

pub fn vwap_view(day: &DayColumns, asked: VwapAsked) -> Value {
    if day.is_empty() {
        return json!({ "from_ts": null, "after": [], "value": [] });
    }
    let of = match asked {
        VwapAsked::Straddle { strike } => StraddleOf::Strike(strike),
        VwapAsked::AtmStraddle => StraddleOf::Atm,
    };
    let first = day.second(0);
    let after: Vec<u64> = (0..day.len())
        .map(|frame| day.second(frame) - first)
        .collect();
    let value = straddle_vwap_line(day, of);
    json!({ "from_ts": first * MILLIS, "after": after, "value": value })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/vwap.rs"]
mod tests;

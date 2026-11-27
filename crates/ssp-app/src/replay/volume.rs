use crate::replay::grid::MILLIS;
use crate::replay::series::{Refused, atm_at, held_strike};
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{QuantityField, Side};
use ssp_core::archive::chain::day::DayColumns;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeOf {
    Straddle { strike: i64 },
    AtmStraddle,
}

pub fn volume_asked(
    day: &DayColumns,
    of: &str,
    strike: Option<i64>,
) -> Option<Result<VolumeOf, Refused>> {
    match of {
        "straddle_volume" => {
            Some(held_strike(day, strike).map(|strike| VolumeOf::Straddle { strike }))
        }
        "atm_straddle_volume" => Some(Ok(VolumeOf::AtmStraddle)),
        _ => None,
    }
}

fn pair_at(day: &DayColumns, frame: usize, strike: i64) -> Option<u64> {
    let position = day.strikes(frame).binary_search(&strike).ok()?;
    let call = day.quantity(frame, Side::Call, QuantityField::Volume, position);
    call.checked_add(day.quantity(frame, Side::Put, QuantityField::Volume, position))
}

pub fn volume_view(day: &DayColumns, of: VolumeOf) -> Value {
    if day.is_empty() {
        return json!({ "from_ts": null, "after": [], "value": [] });
    }
    let first = day.second(0);
    let frames = 0..day.len();
    let after: Vec<u64> = frames
        .clone()
        .map(|frame| day.second(frame) - first)
        .collect();
    let strikes: Vec<Option<i64>> = frames
        .clone()
        .map(|frame| match of {
            VolumeOf::Straddle { strike } => Some(strike),
            VolumeOf::AtmStraddle => atm_at(day, frame),
        })
        .collect();
    let value: Vec<Option<u64>> = frames
        .zip(&strikes)
        .map(|(frame, strike)| strike.and_then(|strike| pair_at(day, frame, strike)))
        .collect();
    let mut answer = json!({ "from_ts": first * MILLIS, "after": after, "value": value });
    if of == VolumeOf::AtmStraddle {
        answer["strike"] = json!(strikes);
    }
    answer
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/volume.rs"]
mod tests;

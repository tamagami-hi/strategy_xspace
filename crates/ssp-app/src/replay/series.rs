use crate::replay::grid::MILLIS;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{PriceField, Side};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::view::nearest_strike;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    Spot,
    Vix,
    Option { side: Side, strike: i64 },
    Straddle { strike: i64 },
    AtmStraddle,
}

pub type Refused = (&'static str, &'static str);

const NEEDS_A_STRIKE: Refused = ("strike_paise", "needed for a strike's chart");
const NO_SUCH_STRIKE: Refused = ("strike_paise", "not a strike of the day");
const NO_SUCH_CHART: Refused = (
    "of",
    "spot, vix, ce, pe, straddle, atm_straddle, atm_iv, ce_iv, pe_iv, straddle_vwap, atm_straddle_vwap, straddle_volume or atm_straddle_volume",
);

fn strikes_of(day: &DayColumns) -> BTreeSet<i64> {
    let mut held = BTreeSet::new();
    let mut seen: &[i64] = &[];
    for frame in 0..day.len() {
        let strikes = day.strikes(frame);
        if strikes != seen {
            held.extend(strikes.iter().copied());
            seen = strikes;
        }
    }
    held
}

pub fn chain_view(day: &DayColumns) -> Value {
    json!({
        "expiry": day.expiry_date().to_string(),
        "strikes": strikes_of(day),
    })
}

pub fn held_strike(day: &DayColumns, strike: Option<i64>) -> Result<i64, Refused> {
    let strike = strike.ok_or(NEEDS_A_STRIKE)?;
    let held = strikes_of(day).contains(&strike);
    held.then_some(strike).ok_or(NO_SUCH_STRIKE)
}

pub fn asked_of(day: &DayColumns, of: &str, strike: Option<i64>) -> Result<Of, Refused> {
    let held = || held_strike(day, strike);
    let option = |side| held().map(|strike| Of::Option { side, strike });
    match of {
        "spot" => Ok(Of::Spot),
        "vix" => Ok(Of::Vix),
        "atm_straddle" => Ok(Of::AtmStraddle),
        "ce" => option(Side::Call),
        "pe" => option(Side::Put),
        "straddle" => held().map(|strike| Of::Straddle { strike }),
        _ => Err(NO_SUCH_CHART),
    }
}

fn option_at(day: &DayColumns, frame: usize, side: Side, strike: i64) -> Option<i64> {
    let position = day.strikes(frame).binary_search(&strike).ok()?;
    day.price(frame, side, PriceField::Ltp, position)
}

fn straddle_at(day: &DayColumns, frame: usize, strike: i64) -> Option<i64> {
    let call = option_at(day, frame, Side::Call, strike)?;
    call.checked_add(option_at(day, frame, Side::Put, strike)?)
}

pub(crate) fn atm_at(day: &DayColumns, frame: usize) -> Option<i64> {
    let strikes = day.strikes(frame);
    nearest_strike(strikes, day.spot(frame)?).map(|position| strikes[position])
}

pub fn series_view(day: &DayColumns, of: &Of) -> Value {
    let frames = 0..day.len();
    let first = day.second(0);
    let after: Vec<u64> = frames
        .clone()
        .map(|frame| day.second(frame) - first)
        .collect();
    let value: Vec<Option<i64>> = frames
        .clone()
        .map(|frame| match of {
            Of::Spot => day.spot(frame),
            Of::Vix => day.vix(frame),
            Of::Option { side, strike } => option_at(day, frame, *side, *strike),
            Of::Straddle { strike } => straddle_at(day, frame, *strike),
            Of::AtmStraddle => straddle_at(day, frame, atm_at(day, frame)?),
        })
        .collect();
    let mut answer = json!({ "from_ts": first * MILLIS, "after": after, "value": value });
    if *of == Of::AtmStraddle {
        let strikes: Vec<Option<i64>> = frames.map(|frame| atm_at(day, frame)).collect();
        answer["strike"] = json!(strikes);
    }
    answer
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/series.rs"]
mod tests;

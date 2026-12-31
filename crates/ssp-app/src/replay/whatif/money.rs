use crate::replay::candle_bars::{PATH_ORDER, bars};
use crate::replay::candle_lines::candle_iv_view_by;
use crate::replay::candle_series::stamped;
use crate::replay::grid::MILLIS;
use crate::replay::iv::IvOf;
use serde_json::{Value, json};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::candles::path::POINTS;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::market_table::minutes::Pricing;
use ssp_core::view::straddle::{StraddlePick, straddle_by};
use ssp_core::whatif::start::Start;

fn each_minute(day: &CandleReplayDay, start: &Start) -> Vec<Option<i64>> {
    let frames = 0..day.len();
    frames
        .map(|frame| start.money(day, day.second(frame)))
        .collect()
}

pub fn straddle_candles(day: &CandleReplayDay, start: &Start) -> Option<Value> {
    let path = day.path_columns(PATH_ORDER)?;
    let strikes = each_minute(day, start);
    let point = |at: usize| {
        let strike = strikes[at / POINTS]?;
        straddle_by(&path, at, StraddlePick::Strike(strike))
    };
    let points: Vec<Option<i64>> = (0..path.len()).map(point).collect();
    let mut answer = bars(&points);
    answer["strike"] = json!(strikes);
    Some(stamped(day, answer))
}

pub fn iv_candles(day: &CandleReplayDay, start: &Start, pricing: Pricing<'_>) -> Value {
    let strikes = each_minute(day, start);
    let of = |frame: usize| IvOf::Both {
        strike: strikes[frame],
    };
    candle_iv_view_by(day, of, pricing)
}

pub fn each_second(day: &DayColumns, start: &Start) -> Vec<(u64, Option<i64>)> {
    let seconds = (0..day.len()).map(|frame| day.second(frame));
    seconds
        .map(|second| (second, start.money(day, second + 1)))
        .collect()
}

pub fn straddle_seconds(day: &DayColumns, start: &Start) -> Option<Value> {
    let strikes = each_second(day, start);
    let (first, _) = *strikes.first()?;
    let after: Vec<u64> = strikes.iter().map(|(second, _)| second - first).collect();
    let value = |(frame, (_, strike)): (usize, &(u64, Option<i64>))| {
        straddle_by(day, frame, StraddlePick::Strike((*strike)?))
    };
    let value: Vec<Option<i64>> = strikes.iter().enumerate().map(value).collect();
    let strikes: Vec<Option<i64>> = strikes.iter().map(|(_, strike)| *strike).collect();
    Some(json!({"from_ts": first * MILLIS, "after": after, "value": value, "strike": strikes}))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/whatif/money.rs"]
mod tests;

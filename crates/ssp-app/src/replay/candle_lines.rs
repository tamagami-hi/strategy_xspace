use crate::replay::candle_bars::{NO_FRAME, PATH_ORDER, bars, closes, iv_points_by};
use crate::replay::candle_series::{is_stock, stamped};
use crate::replay::iv::{IvOf, iv_asked};
use crate::replay::series::Refused;
use crate::replay::vwap::{VwapAsked, vwap_asked};
use serde_json::{Value, json};
use ssp_core::candles::minutes::{Traded, straddle_bar};
use ssp_core::candles::path::POINTS;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::market_table::minutes::Pricing;
use ssp_core::view::vwap::{Bar, bar_stamps, stamp_by};

const MINUTES: &str = "minutes";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandleLine {
    Iv(IvOf),
    Vwap(VwapAsked),
}

pub fn candle_line_asked(
    day: &CandleReplayDay,
    of: &str,
    strike: Option<i64>,
) -> Option<Result<CandleLine, Refused>> {
    if is_stock(day) || !day.has_chain() {
        return None;
    }
    let days = day.days();
    let chain = days.chain()?;
    if let Some(asked) = iv_asked(chain, of, strike) {
        return Some(asked.map(CandleLine::Iv));
    }
    vwap_asked(chain, of, strike).map(|asked| asked.map(CandleLine::Vwap))
}

fn framed(day: &CandleReplayDay, mut answer: Value) -> Value {
    answer["worked_from"] = json!(MINUTES);
    stamped(day, answer)
}

fn bar_at(day: &CandleReplayDay, frame: usize, asked: VwapAsked) -> Bar {
    straddle_bar(
        day.second(frame),
        day.strikes(),
        day.spot(frame).close(),
        asked.straddle(),
        |side, position| day.leg(frame, side, position).map(|cell| Traded::of(&cell)),
    )
}

pub fn candle_vwap_view(day: &CandleReplayDay, asked: VwapAsked) -> Value {
    let stamps = bar_stamps((0..day.len()).map(|frame| bar_at(day, frame, asked)));
    let value: Vec<Option<f64>> = (0..day.len())
        .map(|frame| stamp_by(&stamps, day.second(frame)))
        .collect();
    framed(day, json!({ "value": value }))
}

pub fn candle_iv_view(day: &CandleReplayDay, of: IvOf, pricing: Pricing<'_>) -> Value {
    candle_iv_view_by(day, |_| of, pricing)
}

pub fn candle_iv_view_by(
    day: &CandleReplayDay,
    of: impl Fn(usize) -> IvOf,
    pricing: Pricing<'_>,
) -> Value {
    let points = day.path_columns(PATH_ORDER).map_or_else(
        || vec![(Err(NO_FRAME), None); day.len() * POINTS],
        |path| iv_points_by(path, |at| of(at / POINTS), pricing),
    );
    let ivs: Vec<Option<i64>> = points.iter().map(|(iv, _)| iv.ok()).collect();
    let at_close = closes(&points);
    let unknown: Vec<Option<&str>> = at_close.iter().map(|(iv, _)| iv.err()).collect();
    let mut answer = bars(&ivs);
    answer["unknown"] = json!(unknown);
    if !matches!(of(0), IvOf::Option { .. }) {
        let strikes: Vec<Option<i64>> = at_close.iter().map(|(_, atm)| *atm).collect();
        answer["strike"] = json!(strikes);
    }
    framed(day, answer)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/candle_lines.rs"]
mod tests;

use crate::replay::candle_series::{is_stock, sourced};
use crate::replay::grid::MILLIS;
use crate::replay::iv::{IvOf, iv_asked};
use crate::replay::series::Refused;
use crate::replay::vwap::{VwapAsked, vwap_asked};
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::candles::iv::close_iv;
use ssp_core::candles::minutes::{Traded, straddle_bar};
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::registry::minutes::Pricing;
use ssp_core::registry::table::Registry;
use ssp_core::view::atm::NoAtm;
use ssp_core::view::vwap::{Bar, bar_stamps, stamp_by};
use ssp_core::view::{Snapshot, View};

const MINUTES: &str = "minutes";
const HUNDREDTHS_OF_A_PERCENT: f64 = 10_000.0;
const NO_FRAME: &str = "no_frame";
const NO_STRIKE: &str = "no_strike";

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
    let first = (!day.is_empty()).then(|| day.second(0));
    let after: Vec<u64> = (0..day.len())
        .map(|frame| day.second(frame) - first.unwrap_or_default())
        .collect();
    answer["from_ts"] = json!(first.map(|second| second * MILLIS));
    answer["after"] = json!(after);
    answer["worked_from"] = json!(MINUTES);
    sourced(answer, day)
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

fn iv_of(snapshot: &Snapshot<'_>, of: IvOf, pricing: Pricing<'_>) -> Result<f64, &'static str> {
    let side_iv = |side, position| close_iv(snapshot, side, position, pricing);
    let iv = match of {
        IvOf::Atm => {
            let atm = snapshot.atm_or_why().map_err(NoAtm::code)?;
            let call = side_iv(Side::Call, atm).map_err(|unknown| unknown.code())?;
            let put = side_iv(Side::Put, atm).map_err(|unknown| unknown.code())?;
            (call + put) / 2.0
        }
        IvOf::Option { side, strike } => {
            let position = snapshot
                .strikes()
                .binary_search(&strike)
                .map_err(|_| NO_STRIKE)?;
            side_iv(side, position).map_err(|unknown| unknown.code())?
        }
    };
    Ok(iv)
}

pub fn candle_iv_view(day: &CandleReplayDay, of: IvOf, pricing: Pricing<'_>) -> Value {
    let registry = Registry::default();
    let mut view = View::new(day.days(), &registry);
    if let Some(last) = day.len().checked_sub(1) {
        view.advance(day.second(last));
    }
    let worked: Vec<(Result<f64, &str>, Option<i64>)> = (0..day.len())
        .map(|frame| match view.at(day.second(frame)) {
            Some(snapshot) => {
                let atm = snapshot.atm().map(|position| snapshot.strikes()[position]);
                (iv_of(&snapshot, of, pricing), atm)
            }
            None => (Err(NO_FRAME), None),
        })
        .collect();
    let value: Vec<Option<i64>> = worked
        .iter()
        .map(|(iv, _)| {
            iv.as_ref()
                .ok()
                .map(|iv| (iv * HUNDREDTHS_OF_A_PERCENT).round() as i64)
        })
        .collect();
    let unknown: Vec<Option<&str>> = worked.iter().map(|(iv, _)| iv.err()).collect();
    let mut answer = json!({ "value": value, "unknown": unknown });
    if of == IvOf::Atm {
        let strikes: Vec<Option<i64>> = worked.iter().map(|(_, atm)| *atm).collect();
        answer["strike"] = json!(strikes);
    }
    framed(day, answer)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/candle_lines.rs"]
mod tests;

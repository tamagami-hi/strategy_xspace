use crate::replay::grid::MILLIS;
use crate::replay::series::{Of, Refused, asked_of, series_view};
use crate::replay::stock::ONLY_ITS_SPOT;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::archive::layout::{MatrixKind, Underlying};
use ssp_core::candles::close_greeks::{CandleGreeks, Missing, SideGreeks};
use ssp_core::candles::frame::Cell;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::exchange::{UnderlyingKind, exchange_of};
use ssp_core::instrument::key::InstrumentKey;
use ssp_core::instrument::of_day::option_key;
use ssp_core::market_table::minutes::Pricing;
use time::Date;

const CANDLES: &str = "candles";
const FYERS: &str = "fyers";
const FYERS_OR_COMPUTED: &str = "fyers_or_computed";
const NO_CHAIN_FILE: Refused = ("of", "no chain file for this day");
const CHAIN_LINES: [&str; 9] = [
    "ce",
    "pe",
    "straddle",
    "atm_straddle",
    "atm_iv",
    "ce_iv",
    "pe_iv",
    "straddle_vwap",
    "atm_straddle_vwap",
];
const SPOT_ONLY_LINES: Refused = ("of", "spot or vix: a spot-only day has no chain file");

pub(crate) fn sourced(mut answer: Value, day: &CandleReplayDay) -> Value {
    answer["source"] = json!(CANDLES);
    answer["step_seconds"] = json!(day.step_seconds());
    answer
}

pub(crate) fn cells_view(
    day: &CandleReplayDay,
    cell_at: impl Fn(usize) -> Cell,
    symbol: Option<&str>,
) -> Value {
    let cells: Vec<Cell> = (0..day.len()).map(cell_at).collect();
    let first = (!day.is_empty()).then(|| day.second(0));
    let after: Vec<u64> = (0..day.len())
        .map(|frame| day.second(frame) - first.unwrap_or_default())
        .collect();
    let prices = |price: fn(&Cell) -> Option<i64>| cells.iter().map(price).collect::<Vec<_>>();
    let counts = |count: fn(&Cell) -> Option<u64>| cells.iter().map(count).collect::<Vec<_>>();
    let answer = json!({
        "from_ts": first.map(|second| second * MILLIS),
        "after": after,
        "value": prices(Cell::close),
        "open": prices(Cell::open),
        "high": prices(Cell::high),
        "low": prices(Cell::low),
        "volume": counts(Cell::volume),
        "oi": counts(Cell::oi),
        "symbol": symbol,
    });
    sourced(answer, day)
}

pub(crate) fn is_stock(day: &CandleReplayDay) -> bool {
    let days = day.days();
    let first = days.matrices().first();
    first.is_some_and(|matrix| matrix.kind() == MatrixKind::Stocks)
}

fn position_of(day: &CandleReplayDay, strike: i64) -> Option<usize> {
    day.strikes().binary_search(&strike).ok()
}

fn chain_series(day: &CandleReplayDay, of: &str, strike: Option<i64>) -> Result<Value, Refused> {
    let days = day.days();
    let chain = days.chain().ok_or(NO_CHAIN_FILE)?;
    let asked = asked_of(chain, of, strike)?;
    Ok(match asked {
        Of::Spot => cells_view(day, |frame| day.spot(frame), Some(day.spot_symbol())),
        Of::Vix => cells_view(day, |frame| day.vix(frame), day.vix_symbol()),
        Of::Option { side, strike } => {
            let position = position_of(day, strike);
            let leg = |frame| {
                let cell = position.and_then(|position| day.leg(frame, side, position));
                cell.unwrap_or_default()
            };
            cells_view(day, leg, None)
        }
        Of::Straddle { .. } | Of::AtmStraddle => sourced(series_view(chain, &asked), day),
    })
}

pub fn candle_series(
    day: &CandleReplayDay,
    of: &str,
    strike: Option<i64>,
) -> Result<Value, Refused> {
    if is_stock(day) {
        return match of {
            "spot" => Ok(cells_view(
                day,
                |frame| day.spot(frame),
                Some(day.spot_symbol()),
            )),
            _ => Err(ONLY_ITS_SPOT),
        };
    }
    if day.has_chain() {
        return chain_series(day, of, strike);
    }
    match of {
        "spot" => Ok(cells_view(
            day,
            |frame| day.spot(frame),
            Some(day.spot_symbol()),
        )),
        "vix" => Ok(cells_view(day, |frame| day.vix(frame), day.vix_symbol())),
        of if CHAIN_LINES.contains(&of) => Err(NO_CHAIN_FILE),
        _ => Err(SPOT_ONLY_LINES),
    }
}

fn side_view(cell: Cell, key: Option<InstrumentKey>, greeks: SideGreeks) -> Value {
    json!({
        "key": key.map(|key| key.to_string()),
        "ltp_paise": cell.close(),
        "open_paise": cell.open(),
        "high_paise": cell.high(),
        "low_paise": cell.low(),
        "bid_paise": null,
        "ask_paise": null,
        "volume": cell.volume(),
        "oi": cell.oi(),
        "iv": greeks.iv,
        "delta": greeks.delta,
        "iv_computed": greeks.iv_computed,
        "delta_computed": greeks.delta_computed,
        "greeks_unknown": greeks.missing.map(Missing::code),
    })
}

fn side_key(
    underlying: Underlying,
    expiry: Option<Date>,
    strike_paise: i64,
    side: Side,
) -> Option<InstrumentKey> {
    let name = underlying.name();
    exchange_of(UnderlyingKind::Index, name)?;
    option_key(name, expiry?, strike_paise, side).ok()
}

pub fn candle_chain(
    day: &CandleReplayDay,
    underlying: Underlying,
    second: u64,
    pricing: Pricing<'_>,
) -> Option<Value> {
    let frame = day.closed_by(second)?;
    let greeks = CandleGreeks::at(day.days(), second, pricing);
    let side = |side, position, strike| {
        let cell = day.leg(frame, side, position).unwrap_or_default();
        let read = greeks.side(cell, side, position);
        side_view(cell, side_key(underlying, day.expiry(), strike, side), read)
    };
    let strikes: Vec<Value> = day
        .strikes()
        .iter()
        .enumerate()
        .map(|(position, strike)| {
            json!({
                "strike_paise": strike,
                "ce": side(Side::Call, position, *strike),
                "pe": side(Side::Put, position, *strike),
            })
        })
        .collect();
    Some(json!({
        "ts": day.second(frame) * MILLIS,
        "spot_paise": day.spot(frame).close(),
        "vix_x100": day.vix(frame).close(),
        "expiry": day.expiry().map(|expiry| expiry.to_string()),
        "forward_paise": null,
        "risk_free_rate_ppb": null,
        "source": CANDLES,
        "greeks_source": if greeks.computing() { FYERS_OR_COMPUTED } else { FYERS },
        "step_seconds": day.step_seconds(),
        "strikes": strikes,
    }))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/candle_series.rs"]
mod tests;

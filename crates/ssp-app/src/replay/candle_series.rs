use crate::replay::grid::MILLIS;
use crate::replay::series::{Of, Refused, asked_of, series_view};
use crate::replay::stock::ONLY_ITS_SPOT;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::archive::layout::MatrixKind;
use ssp_core::candles::frame::Cell;
use ssp_core::candles::replay_day::CandleReplayDay;

const CANDLES: &str = "candles";
const FYERS: &str = "fyers";
const FYERS_NONE: &str = "fyers_none";
const PERCENT: f64 = 100.0;
const NOT_DRAWN: Refused = ("of", "not drawn on a candle day (Q-97)");
const NO_CHAIN_FILE: Refused = ("of", "no chain file for this day");
const NOT_DRAWN_ON_CANDLES: [&str; 5] = [
    "atm_iv",
    "ce_iv",
    "pe_iv",
    "straddle_vwap",
    "atm_straddle_vwap",
];
const CHAIN_LINES: [&str; 4] = ["ce", "pe", "straddle", "atm_straddle"];
const SPOT_ONLY_LINES: Refused = ("of", "spot or vix: a spot-only day has no chain file");

fn sourced(mut answer: Value, day: &CandleReplayDay) -> Value {
    answer["source"] = json!(CANDLES);
    answer["step_seconds"] = json!(day.step_seconds());
    answer
}

fn cells_view(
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

fn is_stock(day: &CandleReplayDay) -> bool {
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
    if NOT_DRAWN_ON_CANDLES.contains(&of) {
        return Err(NOT_DRAWN);
    }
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

fn side_view(cell: Cell) -> Value {
    let greeks_known = cell.iv().is_some() && cell.delta().is_some();
    let unknown = (cell.exists() && !greeks_known).then_some(FYERS_NONE);
    json!({
        "security_id": null,
        "ltp_paise": cell.close(),
        "open_paise": cell.open(),
        "high_paise": cell.high(),
        "low_paise": cell.low(),
        "bid_paise": null,
        "ask_paise": null,
        "volume": cell.volume(),
        "oi": cell.oi(),
        "iv": cell.iv().map(|iv| iv / PERCENT),
        "delta": cell.delta(),
        "greeks_unknown": unknown,
    })
}

pub fn candle_chain(day: &CandleReplayDay, second: u64) -> Option<Value> {
    let frame = day.closed_by(second)?;
    let side = |side, position| side_view(day.leg(frame, side, position).unwrap_or_default());
    let strikes: Vec<Value> = day
        .strikes()
        .iter()
        .enumerate()
        .map(|(position, strike)| {
            json!({
                "strike_paise": strike,
                "ce": side(Side::Call, position),
                "pe": side(Side::Put, position),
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
        "greeks_source": FYERS,
        "step_seconds": day.step_seconds(),
        "strikes": strikes,
    }))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/candle_series.rs"]
mod tests;

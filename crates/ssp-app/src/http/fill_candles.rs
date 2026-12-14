use crate::http::error::ApiError;
use crate::http::results::Opened;
use serde_json::{Value, json};
use ssp_core::results::candles::{CANDLE_FILLS_FILE, CandleFills, FillCandle, beyond_the_fill};
use ssp_core::results::json::read_json;
use ssp_core::results::trades::Trade;
use std::collections::BTreeMap;

pub(crate) type ByFill = BTreeMap<u32, FillCandle>;

pub(crate) fn candles_of(opened: &Opened) -> Result<Option<ByFill>, ApiError> {
    let path = opened.folder.join(CANDLE_FILLS_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let stored: CandleFills = read_json(&path).map_err(ApiError::internal)?;
    Ok(Some(
        stored
            .fills
            .into_iter()
            .map(|candle| (candle.fill_id, candle))
            .collect(),
    ))
}

pub(crate) fn with_candles(mut row: Value, trade: &Trade, candles: Option<&ByFill>) -> Value {
    let Some(candles) = candles else {
        return row;
    };
    let ends = [
        ("entry_candle", Some(trade.entry_fill_id)),
        ("exit_candle", trade.exit_fill_id),
    ];
    for (name, fill) in ends {
        let candle = fill.and_then(|fill| candles.get(&fill));
        row[name] = candle.map_or(Value::Null, shown);
    }
    let exit = trade.exit_fill_id.and_then(|fill| candles.get(&fill));
    if let Some(beyond) = exit.and_then(|exit| beyond_the_fill(trade, exit)) {
        row["exit_candle"]["beyond_fill_paise"] = json!(beyond);
    }
    row
}

fn shown(candle: &FillCandle) -> Value {
    let mut shown = json!({
        "minute_start": candle.minute_start,
        "open": candle.open,
        "high": candle.high,
        "low": candle.low,
        "close": candle.close,
        "frame": candle.frame,
        "point": candle.point,
    });
    if let Some(between) = candle.between {
        shown["between"] = json!(between);
    }
    if candle.floored {
        shown["floored"] = json!(true);
    }
    shown
}

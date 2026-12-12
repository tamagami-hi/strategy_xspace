use crate::replay::candle_series::cells_view;
use crate::replay::series::Refused;
use serde_json::{Value, json};
use ssp_core::candles::frame::Cell;
use ssp_core::candles::replay_day::{CandleFutures, CandleReplayDay, NoCandleFutures};
use time::Date;
use time::macros::format_description;

pub const NO_EXPIRY: Refused = ("expiry", "a future's expiry as YYYY-MM-DD");
pub const NOT_IN_FILE: Refused = ("expiry", "not a future in this day's futures file");
pub const NO_FUTURES_FILE: Refused = ("of", "no futures file for this day");
const REFUSED_FILE: &str = "the day's futures file is refused";

fn expiry_of(asked: Option<&str>) -> Result<Date, Refused> {
    let format = format_description!("[year]-[month]-[day]");
    asked
        .and_then(|text| Date::parse(text, format).ok())
        .ok_or(NO_EXPIRY)
}

fn cell_at(day: &CandleReplayDay, futures: &CandleFutures, frame: usize, expiry: Date) -> Cell {
    let at = futures.at(day.second(frame));
    at.and_then(|at| futures.cell(at, expiry))
        .unwrap_or_default()
}

pub fn candle_future_series(day: &CandleReplayDay, expiry: Option<&str>) -> Result<Value, Refused> {
    let expiry = expiry_of(expiry)?;
    let futures = day.futures().map_err(|_| NO_FUTURES_FILE)?;
    let symbol = futures.symbol(expiry).ok_or(NOT_IN_FILE)?;
    let mut answer = cells_view(
        day,
        |frame| cell_at(day, futures, frame, expiry),
        Some(symbol),
    );
    answer["expiry"] = json!(expiry.to_string());
    Ok(answer)
}

pub fn futures_listed(day: &CandleReplayDay) -> (Value, Value) {
    match day.futures() {
        Ok(futures) => {
            let listed: Vec<Value> = futures
                .expiries()
                .into_iter()
                .map(|expiry| json!({"expiry": expiry.to_string(), "symbol": futures.symbol(expiry)}))
                .collect();
            (json!(listed), Value::Null)
        }
        Err(NoCandleFutures::NoFile { file }) => {
            (json!([]), json!(format!("{}: {file}", NO_FUTURES_FILE.1)))
        }
        Err(NoCandleFutures::Refused { file, .. }) => {
            (json!([]), json!(format!("{REFUSED_FILE}: {file}")))
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/candle_future.rs"]
mod tests;

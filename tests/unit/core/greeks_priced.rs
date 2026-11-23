use crate::archive::chain::columns::{Side, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{fixtures, named, one_frame_day, write_day_file};
use serde_json::Value;
use std::sync::Arc;
use time::macros::date;

pub const TWELVE: f64 = 0.12;
pub const EXPIRY_MS: u64 = 1_793_700_600_000;
pub const SIX_DAYS_MS: u64 = EXPIRY_MS - 6 * 86_400_000;

pub fn reference() -> Vec<Value> {
    let text = std::fs::read_to_string(fixtures().join("greeks/black76.json")).unwrap();
    let parsed: Value = serde_json::from_str(&text).unwrap();
    parsed["cases"].as_array().unwrap().clone()
}

pub fn side_of(case: &Value) -> Side {
    match case["side"].as_str().unwrap() {
        "call" => Side::Call,
        _ => Side::Put,
    }
}

pub fn number(case: &Value, name: &str) -> f64 {
    case[name].as_f64().unwrap()
}

pub fn quoted(price: f64) -> [i64; 2] {
    let paise = price * 100.0;
    [paise.floor() as i64, paise.ceil() as i64]
}

pub fn priced_archive(
    cases: &[&Value],
    timestamp_ms: u64,
    crossed: Option<i64>,
    nudged: Option<i64>,
) -> tempfile::TempDir {
    let frame = priced_frame(cases, timestamp_ms, crossed, nudged, true);
    one_frame_day("NIFTY", "2026-10-28", "2026-11-03", &frame)
}

pub fn unquoted_then_priced(cases: &[&Value], timestamp_ms: u64) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let frames = [
        priced_frame(cases, timestamp_ms, None, None, false),
        priced_frame(cases, timestamp_ms + 1_000, None, None, true),
        priced_frame(cases, timestamp_ms + 2_000, None, None, true),
    ];
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &frames);
    root
}

fn priced_frame(
    cases: &[&Value],
    timestamp_ms: u64,
    crossed: Option<i64>,
    nudged: Option<i64>,
    quoted_book: bool,
) -> Vec<u8> {
    let mut strikes: Vec<i64> = cases
        .iter()
        .map(|c| (number(c, "strike") * 100.0) as i64)
        .collect();
    strikes.dedup();
    let price = |side: &str, strike: i64| {
        let case = cases
            .iter()
            .find(|c| c["side"] == side && (number(c, "strike") * 100.0) as i64 == strike)
            .unwrap();
        quoted(number(case, "price"))
    };
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(timestamp_ms.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(2_455_000i64.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    for (side, offset) in [("call", 0), ("put", 16)] {
        for vector in 0..15 {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in &strikes {
                let nudge = if side == "put" && nudged == Some(*strike) {
                    500
                } else {
                    0
                };
                let [bid, ask] = price(side, *strike).map(|paise| paise + nudge);
                let swapped = side == "put" && crossed == Some(*strike);
                let value = match (vector, swapped) {
                    (5 | 7, _) if !quoted_book => 0,
                    (5, false) | (7, true) => bid,
                    (7, false) => ask,
                    (5, true) => ask + 2,
                    _ => 1,
                };
                frame.extend(value.to_le_bytes());
            }
        }
        if offset == 0 {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in &strikes {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

pub fn six_day_cases(all: &[Value]) -> Vec<&Value> {
    all.iter()
        .filter(|c| {
            number(c, "forward") == 24_567.06
                && number(c, "years") == 6.0 / 365.0
                && number(c, "rate") == 0.055
                && number(c, "sigma") == TWELVE
        })
        .collect()
}

pub fn priced_day(
    cases: &[&Value],
    crossed: Option<i64>,
    nudged: Option<i64>,
) -> (tempfile::TempDir, Arc<DayColumns>) {
    let root = priced_archive(cases, SIX_DAYS_MS, crossed, nudged);
    let day = DayColumns::open(
        root.path(),
        named("NIFTY"),
        date!(2026 - 10 - 28),
        &WIRE_ORDER,
    );
    (root, Arc::new(day.unwrap()))
}

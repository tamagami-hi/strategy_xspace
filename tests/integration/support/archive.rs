use serde_json::Value;
use ssp_core::archive::chain::columns::Side;
use ssp_core::greeks::black76;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use time::Date;
use time::macros::date;

pub const PRICED_DAY: Date = date!(2026 - 10 - 28);
const EXPIRY_MS: u64 = 1_793_700_600_000;
const PRICED_MS: u64 = EXPIRY_MS - 6 * 86_400_000 - 1_000;

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive")
}

pub fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub fn archive_copy() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    copy_tree(&fixtures(), root.path());
    root
}

pub fn write_day(root: &Path, underlying: &str, date: &str, expiry: &str, frames: &[&[u8]]) {
    let mut header = 0u32.to_le_bytes().to_vec();
    header.extend(2u32.to_le_bytes());
    for text in [date, underlying, expiry] {
        header.extend((text.len() as u64).to_le_bytes());
        header.extend(text.as_bytes());
    }
    header.extend(0.052603f64.to_le_bytes());
    let mut raw = Vec::new();
    for record in std::iter::once(&header[..]).chain(frames.iter().copied()) {
        raw.extend((record.len() as u32).to_le_bytes());
        raw.extend(record);
    }
    let folder = root.join("INDICES").join(underlying);
    fs::create_dir_all(&folder).unwrap();
    let compressed = zstd::encode_all(&raw[..], 3).unwrap();
    fs::write(folder.join(format!("{date}.bin.zst")), compressed).unwrap();
}

fn number(case: &Value, name: &str) -> f64 {
    case[name].as_f64().unwrap()
}

fn six_day_cases() -> Vec<Value> {
    let text = fs::read_to_string(fixtures().join("../greeks/black76.json")).unwrap();
    let parsed: Value = serde_json::from_str(&text).unwrap();
    let cases = parsed["cases"].as_array().unwrap();
    cases
        .iter()
        .filter(|case| {
            number(case, "forward") == 24_567.06
                && number(case, "years") == 6.0 / 365.0
                && number(case, "rate") == 0.055
                && number(case, "sigma") == 0.12
        })
        .cloned()
        .collect()
}

pub fn write_priced_day(root: &Path) {
    write_priced_day_but(root, None, &[]);
}

pub fn write_priced_day_traded(
    root: &Path,
    unquoted: Option<(&str, i64)>,
    traded: &[(&str, i64, i64)],
) {
    write_priced_day_but(root, unquoted, traded);
}

fn six_day_strikes(cases: &[Value]) -> Vec<i64> {
    let mut strikes: Vec<i64> = cases
        .iter()
        .map(|case| (number(case, "strike") * 100.0) as i64)
        .collect();
    strikes.dedup();
    strikes
}

fn write_priced_day_but(root: &Path, unquoted: Option<(&str, i64)>, traded: &[(&str, i64, i64)]) {
    let cases = six_day_cases();
    let paise = |case: &Value, name: &str| (number(case, name) * 100.0) as i64;
    let strikes = six_day_strikes(&cases);
    let quoted = |side: &str, strike: i64| {
        let case = cases
            .iter()
            .find(|case| case["side"] == side && paise(case, "strike") == strike)
            .unwrap();
        let price = number(case, "price") * 100.0;
        [price.floor() as i64, price.ceil() as i64]
    };
    let quote = |side: &str, strike: i64| {
        let ltp = traded
            .iter()
            .find(|(each, at, _)| *each == side && *at == strike)
            .map_or(1, |(_, _, paise)| *paise);
        let [bid, ask] = match unquoted == Some((side, strike)) {
            true => [0, 0],
            false => quoted(side, strike),
        };
        [ltp, bid, ask]
    };
    let frame = priced_frame(PRICED_MS, 2_455_000, &strikes, quote);
    let day = PRICED_DAY.to_string();
    write_day(root, "NIFTY", &day, "2026-11-03", &[&frame]);
}

pub fn write_moving_day(root: &Path, forwards: &[f64]) -> Vec<(u64, i64)> {
    let strikes = six_day_strikes(&six_day_cases());
    let (rate, sigma) = (0.055, 0.12);
    let mut frames = Vec::new();
    let mut seconds = Vec::new();
    for (at, forward) in forwards.iter().enumerate() {
        let ms = PRICED_MS + at as u64 * 1_000;
        let years = (EXPIRY_MS - ms) as f64 / (365.0 * 86_400_000.0);
        let spot = (forward * (-rate * years).exp() * 100.0).round() as i64;
        let price = |side: &str, strike: i64| {
            let side = match side {
                "call" => Side::Call,
                _ => Side::Put,
            };
            let values = black76(side, *forward, strike as f64 / 100.0, years, rate, sigma);
            let paise = values.unwrap().price * 100.0;
            [1, paise.floor() as i64, paise.ceil() as i64]
        };
        frames.push(priced_frame(ms, spot, &strikes, price));
        seconds.push((ms / 1_000, spot));
    }
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day(
        root,
        "NIFTY",
        &PRICED_DAY.to_string(),
        "2026-11-03",
        &frames,
    );
    seconds
}

fn priced_frame(
    ms: u64,
    spot: i64,
    strikes: &[i64],
    quoted: impl Fn(&str, i64) -> [i64; 3],
) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(ms.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(spot.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    for side in ["call", "put"] {
        for vector in 0..15 {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in strikes {
                let [ltp, bid, ask] = quoted(side, *strike);
                let value = match vector {
                    0 => ltp,
                    5 => bid,
                    7 => ask,
                    _ => 1,
                };
                frame.extend(value.to_le_bytes());
            }
        }
        if side == "call" {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in strikes {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

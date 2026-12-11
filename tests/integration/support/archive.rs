use serde_json::Value;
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
    write_priced_day_but(root, None);
}

pub fn write_priced_day_unquoted(root: &Path, side: &str, strike_paise: i64) {
    write_priced_day_but(root, Some((side, strike_paise)));
}

fn write_priced_day_but(root: &Path, unquoted: Option<(&str, i64)>) {
    let cases = six_day_cases();
    let paise = |case: &Value, name: &str| (number(case, name) * 100.0) as i64;
    let mut strikes: Vec<i64> = cases.iter().map(|case| paise(case, "strike")).collect();
    strikes.dedup();
    let quoted = |side: &str, strike: i64| {
        let case = cases
            .iter()
            .find(|case| case["side"] == side && paise(case, "strike") == strike)
            .unwrap();
        let price = number(case, "price") * 100.0;
        [price.floor() as i64, price.ceil() as i64]
    };
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(PRICED_MS.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(2_455_000i64.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    for side in ["call", "put"] {
        for vector in 0..15 {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in &strikes {
                let [bid, ask] = match unquoted == Some((side, *strike)) {
                    true => [0, 0],
                    false => quoted(side, *strike),
                };
                let value = match vector {
                    5 => bid,
                    7 => ask,
                    _ => 1,
                };
                frame.extend(value.to_le_bytes());
            }
        }
        if side == "call" {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in &strikes {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    let day = PRICED_DAY.to_string();
    write_day(root, "NIFTY", &day, "2026-11-03", &[&frame]);
}

use crate::archive::framing::{Framer, Step};
use crate::archive::source;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

pub fn manifest() -> &'static Value {
    static MANIFEST: OnceLock<Value> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        let text = std::fs::read_to_string(fixtures().join("manifest.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    })
}

pub fn files() -> &'static [Value] {
    manifest()["files"].as_array().unwrap()
}

pub fn file(path: &str) -> &'static Value {
    files()
        .iter()
        .find(|file| file["path"] == path)
        .unwrap_or_else(|| panic!("{path} is not in the manifest"))
}

pub fn read_failed(file: &Value) -> bool {
    file["file_error"] == "read"
}

pub fn records(entry: &Value) -> Vec<(u64, Vec<u8>)> {
    let path = fixtures().join(entry["path"].as_str().unwrap());
    let mut framer = Framer::new(source::open(&path).unwrap().reader);
    let mut found = Vec::new();
    while let Step::Record(record) = framer.next_step().unwrap() {
        found.push((record.offset, record.payload.to_vec()));
    }
    found
}

pub fn strikes_of(frame: &Value) -> Vec<i64> {
    if let Some(strikes) = frame["strikes"].as_array() {
        return strikes.iter().map(|s| s.as_i64().unwrap()).collect();
    }
    let first = frame["first_strike"].as_i64().unwrap();
    let step = frame["step"].as_i64().unwrap();
    (0..frame["width"].as_i64().unwrap())
        .map(|k| first + k * step)
        .collect()
}

pub fn flag(frame: &Value, name: &str) -> bool {
    frame[name].as_bool().unwrap_or(false)
}

pub fn zero_cell(frame: &Value, side: &str, column: &str, position: usize) -> bool {
    frame["zero_cells"].as_array().is_some_and(|cells| {
        cells.iter().any(|cell| {
            cell["side"] == side && cell["column"] == column && cell["position"] == position
        })
    })
}

pub fn price_value(strike: i64, mark: i64, price_index: i64, side: i64) -> i64 {
    strike + 100 * mark + 10 * price_index + side
}

pub fn quantity_value(mark: u64, quantity_index: u64, position: u64, side: u64) -> u64 {
    1_000_000 * (quantity_index + 1) + 10_000 * mark + 10 * position + side
}

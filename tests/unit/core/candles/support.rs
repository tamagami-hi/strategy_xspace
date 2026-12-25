use crate::candles::frame::Cell;
use crate::candles::names::Place;
use crate::candles::share_scale::ScaleTables;
use crate::tables::RiskFreeRateRow;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tempfile::TempDir;
use time::macros::date;

pub const OVERLAP_CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst";
pub const WIDE_CHAIN: &str = "1MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst";
pub const EQUITY_V2: &str = "1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst";
pub const EQUITY_V1: &str = "1MIN/EQUITY/NSE/2024/2024-03-27.bin.zst";

pub const RATED: ScaleTables<'static> = ScaleTables {
    rates: &[RiskFreeRateRow {
        id: 1,
        effective_from: date!(2024 - 01 - 01),
        rate_ppb: 65_000_000,
    }],
    holidays: &[],
};

pub fn candle_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles")
}

pub fn ohlc() -> PathBuf {
    candle_fixtures().join("OHLC")
}

pub fn copied(root: &Path) -> TempDir {
    let held = tempfile::tempdir().expect("a temporary folder");
    copy_into(root, held.path());
    held
}

pub fn copy_into(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).expect("a fixture folder") {
        let entry = entry.expect("a fixture entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("a file type").is_dir() {
            fs::create_dir_all(&target).expect("a copied folder");
            copy_into(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("a copied file");
        }
    }
}

type Greek = fn(&Cell) -> Option<f64>;

pub fn manifest() -> &'static Value {
    static MANIFEST: OnceLock<Value> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        let text = std::fs::read_to_string(candle_fixtures().join("manifest.json"))
            .expect("the candle fixtures' manifest is committed");
        serde_json::from_str(&text).expect("the manifest is JSON")
    })
}

pub fn place(relative: &str) -> Place {
    Place::of_relative(Path::new(relative)).expect("a fixture's path names its place")
}

pub fn number(value: &Value) -> u64 {
    value.as_u64().expect("a count")
}

pub fn assert_tally(cells: &[Cell], tally: &Value, at: &str) {
    assert_eq!(cells.len() as u64, number(&tally["cells"]), "{at}: cells");
    let flags = &tally["flags"];
    let count = |known: fn(&Cell) -> bool| cells.iter().filter(|c| known(c)).count() as u64;
    assert_eq!(
        count(|c| c.close().is_some()),
        number(&flags["1"]),
        "{at}: closes"
    );
    assert_eq!(
        count(|c| c.volume().is_some()),
        number(&flags["2"]),
        "{at}: volumes"
    );
    assert_eq!(count(|c| c.oi().is_some()), number(&flags["4"]), "{at}: OI");
    assert_eq!(count(|c| c.iv().is_some()), number(&flags["8"]), "{at}: IV");
    assert_eq!(
        count(|c| c.delta().is_some()),
        number(&flags["16"]),
        "{at}: delta"
    );
    assert_eq!(
        count(|c| c.gamma().is_some()),
        number(&flags["32"]),
        "{at}: gamma"
    );
    assert_eq!(
        count(|c| c.theta().is_some()),
        number(&flags["64"]),
        "{at}: theta"
    );
    assert_eq!(
        count(|c| c.vega().is_some()),
        number(&flags["128"]),
        "{at}: vega"
    );
    let sums = &tally["sums"];
    let price = |of: fn(&Cell) -> Option<i64>| cells.iter().filter_map(of).sum::<i64>();
    assert_eq!(
        price(Cell::open),
        sums["open"].as_i64().unwrap(),
        "{at}: opens"
    );
    assert_eq!(
        price(Cell::high),
        sums["high"].as_i64().unwrap(),
        "{at}: highs"
    );
    assert_eq!(
        price(Cell::low),
        sums["low"].as_i64().unwrap(),
        "{at}: lows"
    );
    assert_eq!(
        price(Cell::close),
        sums["close"].as_i64().unwrap(),
        "{at}: closes"
    );
    let quantity = |of: fn(&Cell) -> Option<u64>| cells.iter().filter_map(of).sum::<u64>();
    assert_eq!(
        quantity(Cell::volume),
        number(&sums["volume"]),
        "{at}: volume"
    );
    assert_eq!(quantity(Cell::oi), number(&sums["oi"]), "{at}: OI");
    let greeks: [(&str, Greek); 5] = [
        ("iv", Cell::iv),
        ("delta", Cell::delta),
        ("gamma", Cell::gamma),
        ("theta", Cell::theta),
        ("vega", Cell::vega),
    ];
    for (name, of) in greeks {
        let sum: f64 = cells.iter().filter_map(of).sum();
        let expected = tally["greeks"][name].as_f64().unwrap();
        assert!(
            (sum - expected).abs() <= 1e-9 * expected.abs().max(1.0),
            "{at}: {name}"
        );
    }
}

pub fn path_week() -> PathBuf {
    candle_fixtures().join("PATH")
}

pub fn cas_week() -> PathBuf {
    candle_fixtures().join("RUN_CAS")
}

const WORD: usize = 8;

pub fn repriced(file: &Path, stamp_ms: u64, (at, price): (usize, usize), paise: i64) {
    let mut raw = zstd::decode_all(fs::File::open(file).unwrap()).unwrap();
    let stamp = [1u32.to_le_bytes().as_slice(), &stamp_ms.to_le_bytes()].concat();
    let frame = raw.windows(stamp.len()).position(|bytes| bytes == stamp);
    let flags = frame.expect("a frame at that stamp") + stamp.len() + WORD;
    let width = u64::from_le_bytes(raw[flags..flags + WORD].try_into().unwrap()) as usize;
    let column = flags + WORD + width + price * (WORD + WORD * width) + WORD;
    let cell = column + WORD * at;
    raw[cell..cell + WORD].copy_from_slice(&paise.to_le_bytes());
    fs::write(file, zstd::encode_all(&raw[..], 3).unwrap()).unwrap();
}

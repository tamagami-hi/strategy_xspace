use crate::archive::framing::{Framer, Step};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::{BookSide, DepthField, Leg, MatrixPrice, MatrixQuantity};
use crate::archive::support::{decompressed, fixtures, manifest};
use serde_json::Value;
use std::path::PathBuf;

pub fn matrix() -> &'static Value {
    &manifest()["matrix"]
}

pub fn matrix_files() -> &'static [Value] {
    matrix()["files"].as_array().unwrap()
}

pub fn matrix_file(path: &str) -> &'static Value {
    matrix_files()
        .iter()
        .find(|file| file["path"] == path)
        .unwrap_or_else(|| panic!("{path} is not in the manifest's matrix files"))
}

pub fn matrix_days() -> &'static [Value] {
    matrix()["days"].as_array().unwrap()
}

pub fn matrix_day(root: &str, kind: &str) -> &'static Value {
    matrix_days()
        .iter()
        .find(|day| day["root"] == root && day["kind"] == kind)
        .unwrap_or_else(|| panic!("{root} {kind} is not in the manifest's matrix days"))
}

pub fn kind_of(file: &Value) -> MatrixKind {
    match file["kind"].as_str().unwrap() {
        "STOCKS" => MatrixKind::Stocks,
        "INDICES_FnO" => MatrixKind::IndexFno,
        other => panic!("{other} is not a matrix folder"),
    }
}

pub fn path_of(file: &Value) -> PathBuf {
    fixtures().join(file["path"].as_str().unwrap())
}

pub fn records(file: &Value) -> Vec<Vec<u8>> {
    let raw = decompressed(&path_of(file));
    let mut framer = Framer::new(raw.as_slice());
    let mut found = Vec::new();
    while let Ok(Step::Record(record)) = framer.next_step() {
        found.push(record.payload.to_vec());
    }
    found
}

pub const LEG_NAMES: [(&str, Leg); 4] = [
    ("spot", Leg::Spot),
    ("fut_current", Leg::FutCurrent),
    ("fut_mid", Leg::FutMid),
    ("fut_far", Leg::FutFar),
];

pub const PRICE_NAMES: [(&str, MatrixPrice); 5] = [
    ("ltp", MatrixPrice::Ltp),
    ("ohlc_open", MatrixPrice::OhlcOpen),
    ("ohlc_high", MatrixPrice::OhlcHigh),
    ("ohlc_low", MatrixPrice::OhlcLow),
    ("ohlc_close", MatrixPrice::OhlcClose),
];

pub const QUANTITY_NAMES: [(&str, MatrixQuantity); 6] = [
    ("oi", MatrixQuantity::Oi),
    ("volume", MatrixQuantity::Volume),
    ("buy_quantity", MatrixQuantity::BuyQuantity),
    ("sell_quantity", MatrixQuantity::SellQuantity),
    ("oi_day_high", MatrixQuantity::OiDayHigh),
    ("oi_day_low", MatrixQuantity::OiDayLow),
];

pub const DEPTH_NAMES: [(&str, BookSide, DepthField); 6] = [
    ("bid_price", BookSide::Bid, DepthField::Price),
    ("bid_qty", BookSide::Bid, DepthField::Quantity),
    ("bid_orders", BookSide::Bid, DepthField::Orders),
    ("ask_price", BookSide::Ask, DepthField::Price),
    ("ask_qty", BookSide::Ask, DepthField::Quantity),
    ("ask_orders", BookSide::Ask, DepthField::Orders),
];

pub struct Written<'a> {
    pub frame: &'a Value,
    pub numbers: Vec<u64>,
}

impl Written<'_> {
    pub fn mark(&self) -> u64 {
        self.frame["mark"].as_u64().unwrap()
    }

    pub fn zeroed(&self, leg: &str, column: &str, level: Option<u64>, position: usize) -> bool {
        self.frame["zero_cells"].as_array().is_some_and(|cells| {
            cells.iter().any(|cell| {
                cell["leg"] == leg
                    && cell["column"] == column
                    && cell["level"].as_u64() == level
                    && cell["position"].as_u64() == Some(position as u64)
            })
        })
    }

    pub fn scalar(&self, leg: usize, column: &str, position: usize) -> u64 {
        let (s, m, l) = (self.numbers[position], self.mark(), leg as u64);
        if let Some(p) = PRICE_NAMES.iter().position(|(name, _)| *name == column) {
            return 100_000_000 + 10_000_000 * l + 100_000 * s + 1_000 * m + 10 * p as u64;
        }
        let q = QUANTITY_NAMES
            .iter()
            .position(|(name, _)| *name == column)
            .unwrap() as u64;
        1_000_000_000 * (q + 1) + 10_000_000 * l + 100_000 * s + 1_000 * m
    }

    pub fn depth(&self, leg: usize, column: &str, level: usize, position: usize) -> u64 {
        let (s, m, l, v) = (
            self.numbers[position],
            self.mark(),
            leg as u64,
            level as u64,
        );
        let k = u64::from(column.starts_with("ask"));
        if column.ends_with("price") {
            500_000_000 + 10_000_000 * l + 100_000 * s + 1_000 * m + 100 * v + 10 * k
        } else if column.ends_with("qty") {
            8_000_000_000 + 1_000_000_000 * v + 10_000_000 * l + 100_000 * s + 1_000 * m + k
        } else {
            1_000_000 * (l + 1) + 100_000 * v + 1_000 * s + 10 * m + k
        }
    }
}

pub fn written(frame: &Value) -> Written<'_> {
    Written {
        frame,
        numbers: frame["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|number| number.as_u64().unwrap())
            .collect(),
    }
}

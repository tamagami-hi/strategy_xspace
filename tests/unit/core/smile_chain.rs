use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::parse_date;
use crate::archive::support::{fixtures, named, write_day_file};
use crate::exchange::Exchange;
use crate::tables::{RiskFreeRateRow, Segment, SessionRow};
use serde_json::Value;
use std::ops::Range;
use std::sync::Arc;
use tempfile::TempDir;
use time::macros::{date, time};

const VECTORS: usize = 15;
const BID_VECTOR: usize = 5;
const ASK_VECTOR: usize = 7;
const FILLER: i64 = 1;
const VIX: i64 = 1_234;
const RATE_ID: i64 = 7;
const RATE_PPB: i64 = 55_000_000;

pub const QUOTES: [Column; 2] = [
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
];

#[derive(Debug, Clone)]
pub struct Frame {
    pub timestamp_ms: u64,
    pub spot: i64,
    pub strikes: Vec<i64>,
    pub call_bid: Vec<i64>,
    pub call_ask: Vec<i64>,
    pub put_bid: Vec<i64>,
    pub put_ask: Vec<i64>,
}

fn paise(frame: &Value, name: &str) -> Vec<i64> {
    let values = frame[name].as_array().unwrap();
    values.iter().map(|value| value.as_i64().unwrap()).collect()
}

impl Frame {
    pub fn from_json(frame: &Value) -> Self {
        Self {
            timestamp_ms: frame["timestamp_ms"].as_u64().unwrap(),
            spot: frame["spot"].as_i64().unwrap(),
            strikes: paise(frame, "strikes"),
            call_bid: paise(frame, "call_bid"),
            call_ask: paise(frame, "call_ask"),
            put_bid: paise(frame, "put_bid"),
            put_ask: paise(frame, "put_ask"),
        }
    }

    pub fn at(&self, timestamp_ms: u64) -> Self {
        Self {
            timestamp_ms,
            ..self.clone()
        }
    }

    pub fn quoted(&self, side: Side, position: usize, bid: i64, ask: i64) -> Self {
        let with = |values: &[i64], value: i64| {
            let mut changed = values.to_vec();
            changed[position] = value;
            changed
        };
        match side {
            Side::Call => Self {
                call_bid: with(&self.call_bid, bid),
                call_ask: with(&self.call_ask, ask),
                ..self.clone()
            },
            Side::Put => Self {
                put_bid: with(&self.put_bid, bid),
                put_ask: with(&self.put_ask, ask),
                ..self.clone()
            },
        }
    }

    pub fn blanked(&self, side: Side, position: usize) -> Self {
        self.quoted(side, position, 0, 0)
    }

    pub fn cut(&self, kept: Range<usize>) -> Self {
        let keep = |values: &[i64]| values[kept.clone()].to_vec();
        Self {
            strikes: keep(&self.strikes),
            call_bid: keep(&self.call_bid),
            call_ask: keep(&self.call_ask),
            put_bid: keep(&self.put_bid),
            put_ask: keep(&self.put_ask),
            ..self.clone()
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut frame = 1u32.to_le_bytes().to_vec();
        frame.extend(self.timestamp_ms.to_le_bytes());
        frame.extend(0u64.to_le_bytes());
        frame.extend(self.spot.to_le_bytes());
        frame.extend(VIX.to_le_bytes());
        let filler = vec![FILLER; self.strikes.len()];
        let vector = |frame: &mut Vec<u8>, values: &[i64]| {
            frame.extend((values.len() as u64).to_le_bytes());
            values
                .iter()
                .for_each(|value| frame.extend(value.to_le_bytes()));
        };
        let side = |frame: &mut Vec<u8>, bid: &[i64], ask: &[i64]| {
            for at in 0..VECTORS {
                let values = match at {
                    BID_VECTOR => bid,
                    ASK_VECTOR => ask,
                    _ => &filler,
                };
                vector(frame, values);
            }
        };
        side(&mut frame, &self.call_bid, &self.call_ask);
        vector(&mut frame, &self.strikes);
        side(&mut frame, &self.put_bid, &self.put_ask);
        frame
    }
}

pub fn reference() -> Vec<Value> {
    let text = std::fs::read_to_string(fixtures().join("greeks/smile.json")).unwrap();
    let parsed: Value = serde_json::from_str(&text).unwrap();
    parsed["cases"].as_array().unwrap().clone()
}

pub fn case_named(name: &str) -> Value {
    let found = reference().into_iter().find(|case| case["name"] == name);
    found.unwrap_or_else(|| panic!("{name} is not a case"))
}

pub fn frames_of(case: &Value) -> Vec<Frame> {
    let frames = case["frames"].as_array().unwrap();
    frames.iter().map(Frame::from_json).collect()
}

pub fn open_named(underlying: &str, case: &Value, frames: &[Frame]) -> (TempDir, Arc<DayColumns>) {
    let (day_text, expiry) = (
        case["date"].as_str().unwrap(),
        case["expiry"].as_str().unwrap(),
    );
    let root = tempfile::tempdir().unwrap();
    let bytes: Vec<Vec<u8>> = frames.iter().map(Frame::bytes).collect();
    let records: Vec<&[u8]> = bytes.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), underlying, day_text, expiry, &records);
    let date = parse_date(day_text).unwrap();
    let day = DayColumns::open(root.path(), named(underlying), date, &QUOTES).unwrap();
    (root, Arc::new(day))
}

pub fn open_day(case: &Value, frames: &[Frame]) -> (TempDir, Arc<DayColumns>) {
    open_named("NIFTY", case, frames)
}

pub fn sessions() -> Vec<SessionRow> {
    [Exchange::Nse, Exchange::Bse]
        .map(|exchange| SessionRow {
            id: 0,
            exchange,
            segment: Segment::Fo,
            open: time!(09:15),
            close: time!(15:30),
            expiring_index_close: None,
            effective_from: date!(2024 - 10 - 01),
            verified: false,
            on_date: None,
        })
        .to_vec()
}

pub fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: RATE_ID,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: RATE_PPB,
    }]
}

pub fn rate_id() -> i64 {
    RATE_ID
}

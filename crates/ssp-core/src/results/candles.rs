use serde::{Deserialize, Serialize};

pub const CANDLE_FILLS_FILE: &str = "candle_fills.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FillFrame {
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "next_open")]
    NextOpen,
    #[serde(rename = "extreme_1")]
    Extreme1,
    #[serde(rename = "extreme_2")]
    Extreme2,
    #[serde(rename = "close")]
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandlePoint {
    Open,
    High,
    Low,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillCandle {
    pub fill_id: u32,
    pub minute_start: i64,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub frame: FillFrame,
    pub point: CandlePoint,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CandleFills {
    pub fills: Vec<FillCandle>,
}

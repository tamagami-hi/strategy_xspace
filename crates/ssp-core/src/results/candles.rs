use super::fills::{FillReason, Side};
use super::trades::Trade;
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

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FillBetween {
    pub from: FillFrame,
    pub fraction: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FillCandle {
    pub fill_id: u32,
    pub minute_start: i64,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub frame: FillFrame,
    pub point: CandlePoint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub between: Option<FillBetween>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub floored: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CandleFills {
    pub fills: Vec<FillCandle>,
}

pub fn beyond_the_fill(trade: &Trade, exit: &FillCandle) -> Option<i64> {
    let stopped = matches!(
        trade.exit_reason,
        FillReason::StopLoss | FillReason::Trail | FillReason::OverallSl
    );
    let price = trade.exit_price.filter(|_| stopped)?;
    Some(match trade.side {
        Side::Sell => exit.high - price,
        Side::Buy => price - exit.low,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/candles.rs"]
mod tests;

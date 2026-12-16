pub mod attributes;
pub mod bridge;
pub mod bytes;
pub mod candle_instruments;
pub mod candle_keys;
pub mod candles;
pub mod error;
pub mod key;
pub mod log;
pub mod market;
pub mod matrix;
pub mod minutes;
pub mod rebuild;
pub mod record;
pub mod register;
pub mod security_kind;
pub mod summary;
pub mod table;
pub mod withdrawn;
pub mod writer;

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/golden.rs"]
mod golden;
#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/golden_candles.rs"]
mod golden_candles;
#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/golden_matrix.rs"]
mod golden_matrix;
#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/golden_sensex.rs"]
mod golden_sensex;
#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/golden_stocks.rs"]
mod golden_stocks;
#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/handmade.rs"]
mod handmade;
#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/support.rs"]
pub(crate) mod support;

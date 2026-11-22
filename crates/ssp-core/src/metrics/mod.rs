pub mod benchmark;
pub mod cost_figures;
pub mod day_figures;
pub mod days;
pub mod drawdown;
pub mod intraday;
pub mod objective;
pub mod on_capital;
pub mod report;
pub mod slippage;
pub mod slippage_rows;
pub mod stats;
#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/support.rs"]
pub(crate) mod support;
pub mod trade_figures;
pub mod trades;
pub mod value;

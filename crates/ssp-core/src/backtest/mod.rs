pub mod days;
pub mod input;
pub mod record;
pub mod run;
pub mod session;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/support.rs"]
pub(crate) mod support;
pub mod vix;
pub mod write;

pub use input::{RunError, RunInput, RunSummary};
pub use run::run;

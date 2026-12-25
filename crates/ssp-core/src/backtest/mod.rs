pub mod candle;
mod candle_bars;
mod candle_fills;
mod candle_fills_stock;
mod candle_refusals;
pub mod candle_replay;
mod candle_run;
mod candle_sources;
mod candle_stock;
mod candle_survey;
pub mod candle_trials;
mod candle_walk;
mod carry;
mod closing;
pub mod daily;
pub mod day;
mod day_reads;
pub mod days;
mod entry_iv;
pub mod expressions;
mod finish;
mod groups;
pub mod hybrid;
mod hybrid_days;
mod hybrid_stock;
mod hybrid_walk;
pub mod input;
pub mod left_out;
pub mod level_book;
mod level_defs;
mod level_parts;
mod level_reads;
pub mod matrix;
pub mod not_run;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_support.rs"]
pub(crate) mod ohlc_stock_support;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_support.rs"]
pub(crate) mod ohlc_support;
pub mod prior;
mod purge;
pub mod record;
pub mod run;
pub mod run_source;
mod runner;
pub mod scaled_days;
pub mod session;
mod source_switch;
mod spill;
mod split_day;
pub mod splits;
mod state;
pub mod stood_in;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/support.rs"]
pub(crate) mod support;
mod threads;
pub mod trials;
mod unmarked;
pub mod vix;
mod walk;
mod warm;
mod window;
pub mod write;

pub use candle::CandleRun;
pub use candle_refusals::{refused_on_candle_files, refused_on_its_underlying};
pub use candle_run::{candle_timeframe, one_minute_reason, refused_at_timeframe, run_on_candles};
pub use candle_stock::stock_candle_dates;
pub use daily::refused_in_hybrid;
pub use hybrid::{HybridRun, Prefer, run_hybrid};
pub use input::{Accepted, Extras, RefusedCandle, RunError, RunInput, RunSummary};
pub use run::{run, run_with};
pub use source_switch::WARM_UP_RESTARTED;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/breakeven.rs"]
mod breakeven;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/breakout.rs"]
mod breakout;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/untraded_reads.rs"]
mod untraded_reads;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/conditions.rs"]
mod conditions;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/condition_sides.rs"]
mod condition_sides;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/condition_sides_edges.rs"]
mod condition_sides_edges;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/books.rs"]
mod books;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/books_sides.rs"]
mod books_sides;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/positions.rs"]
mod positions;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/book_replay.rs"]
mod book_replay;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/books_review.rs"]
mod books_review;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/side_stops.rs"]
mod side_stops;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/jump_rule.rs"]
mod jump_rule;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/determinism.rs"]
mod determinism;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/annualised.rs"]
mod annualised;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/candle_close.rs"]
mod candle_close;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/condition_series.rs"]
mod condition_series;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/day_failures.rs"]
mod day_failures;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/entry.rs"]
mod entry;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/bars_day.rs"]
mod bars_day;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/decide_on_bars.rs"]
mod decide_on_bars;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/example_a.rs"]
mod example_a;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/filters.rs"]
mod filters;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/held.rs"]
mod held;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/holds.rs"]
mod holds;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/lazy.rs"]
mod lazy;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/leg_risk.rs"]
mod leg_risk;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/leg_risk_delta.rs"]
mod leg_risk_delta;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/legs.rs"]
mod legs;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/lost_day.rs"]
mod lost_day;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/models.rs"]
mod models;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/named_reads.rs"]
mod named_reads;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/futures_on_a_chain.rs"]
mod futures_on_a_chain;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/last_trade.rs"]
mod last_trade;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/one_at_a_time.rs"]
mod one_at_a_time;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/one_at_a_time_cycles.rs"]
mod one_at_a_time_cycles;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/overall.rs"]
mod overall;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/overall_momentum.rs"]
mod overall_momentum;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/overall_reentry.rs"]
mod overall_reentry;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/premium_floor.rs"]
mod premium_floor;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/premium_floor_conditions.rs"]
mod premium_floor_conditions;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/premium_floor_cycles.rs"]
mod premium_floor_cycles;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/premium_floor_entries.rs"]
mod premium_floor_entries;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/premium_floor_waits.rs"]
mod premium_floor_waits;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/prior_range.rs"]
mod prior_range;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/progress.rs"]
mod progress;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/reentries.rs"]
mod reentries;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/resolution.rs"]
mod resolution;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/strikes.rs"]
mod strikes;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/unfilled.rs"]
mod unfilled;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/usable_days.rs"]
mod usable_days;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/warm_report.rs"]
mod warm_report;

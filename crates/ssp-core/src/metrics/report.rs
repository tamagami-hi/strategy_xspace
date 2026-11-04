use super::days::{days_traded, extreme_day, series, total};
use super::drawdown::max_drawdown;
use super::trades::trade_metrics;
use super::value::Metric;
use crate::results::view::{ViewDay, ViewTrade};
use serde::{Deserialize, Serialize};

pub const METRICS_FILE: &str = "metrics.json";
pub const EXCLUDING_BROKERAGE: &str = "excl. brokerage";
pub const UNVERIFIED_RATES: &str = "charges from unverified rates";
pub const SLIPPAGE_UNSET: &str = "slippage % not set";
pub const LIMITS_BEFORE_SLIPPAGE: &str = "risk limits acted on P&L before the slippage percentage";
pub const OPTIMISTIC_FILLS: &str = "optimistic fill model";
pub const DTE_NOT_APPLIED: &str = "DTE filter not applied: an equity has no expiry";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewFacts {
    pub fills: usize,
    pub brokerage_plan: bool,
    pub unverified_rates: bool,
    pub slippage_pct_set: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metrics {
    pub gross_pnl: Metric,
    pub slippage_measured: Metric,
    pub slippage_pct: Metric,
    pub charges: Metric,
    pub net_pnl: Metric,
    pub trades: Metric,
    pub days_total: Metric,
    pub days_traded: Metric,
    pub pi: Metric,
    pub win_rate: Metric,
    pub avg_win: Metric,
    pub avg_loss: Metric,
    pub best_day: Metric,
    pub worst_day: Metric,
    pub max_drawdown: Metric,
    pub max_drawdown_trading_days: Metric,
    pub max_drawdown_calendar_days: Metric,
    pub labels: Vec<String>,
}

pub fn compute(days: &[ViewDay], trades: &[ViewTrade], facts: ViewFacts) -> Metrics {
    let series = series(days);
    let n = series.len();
    let traded = days_traded(&series);
    let drawdown = max_drawdown(&series);
    let by_trade = trade_metrics(trades);
    let slippage_pct = if facts.slippage_pct_set {
        total(&series, |day| day.pct_slippage, facts.fills)
    } else {
        Metric::paise(None, facts.fills)
    };
    Metrics {
        gross_pnl: total(&series, |day| day.gross_pnl, n),
        slippage_measured: total(&series, |day| day.spread_slippage, facts.fills),
        slippage_pct,
        charges: total(&series, |day| day.charges, facts.fills),
        net_pnl: total(&series, |day| day.net_pnl, n),
        trades: by_trade.trades,
        days_total: Metric::count(n, n),
        days_traded: Metric::count(traded, n),
        pi: Metric::ratio(traded, n),
        win_rate: by_trade.win_rate,
        avg_win: by_trade.avg_win,
        avg_loss: by_trade.avg_loss,
        best_day: extreme_day(&series, true),
        worst_day: extreme_day(&series, false),
        max_drawdown: drawdown.depth,
        max_drawdown_trading_days: drawdown.trading_days,
        max_drawdown_calendar_days: drawdown.calendar_days,
        labels: labels(facts),
    }
}

pub fn labels(facts: ViewFacts) -> Vec<String> {
    [
        (!facts.brokerage_plan, EXCLUDING_BROKERAGE),
        (facts.unverified_rates, UNVERIFIED_RATES),
        (!facts.slippage_pct_set, SLIPPAGE_UNSET),
        (facts.slippage_pct_set, LIMITS_BEFORE_SLIPPAGE),
    ]
    .into_iter()
    .filter(|(applies, _)| *applies)
    .map(|(_, label)| label.to_string())
    .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/report.rs"]
mod tests;

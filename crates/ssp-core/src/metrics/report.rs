use super::benchmark::benchmark_figures;
use super::cost_figures::{ComponentTotals, CostFacts, cost_figures};
use super::counted::{TradeUnit, counted};
use super::day_figures::{DrawdownRow, Periods, day_figures};
use super::days::{days_traded, extreme_day, series, total};
use super::drawdown::max_drawdown;
use super::on_capital::capital_figures;
use super::positions::Positions;
use super::value::{Measured, Metric, Unit};
use crate::results::view::{RateUsed, ViewDay};
use serde::{Deserialize, Serialize};

pub const METRICS_FILE: &str = "metrics.json";
pub const EXCLUDING_BROKERAGE: &str = "excl. brokerage";
pub const UNVERIFIED_RATES: &str = "charges from unverified rates";
pub const BROKERAGE_FLOOR: &str = "brokerage at least: no freeze quantity in force";
pub const SLIPPAGE_UNSET: &str = "slippage % not set";
pub const LIMITS_BEFORE_SLIPPAGE: &str = "risk limits acted on P&L before the slippage percentage";
pub const OPTIMISTIC_FILLS: &str = "optimistic fill model";
pub const DTE_NOT_APPLIED: &str = "DTE filter not applied: an equity has no expiry";
pub const SHARPE_OF_PNL: &str = "Sharpe of P&L";
pub const NO_SPECIAL_SESSION: &str = "no special session in the run to leave out";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewFacts {
    pub fills: usize,
    pub brokerage_plan: bool,
    pub unverified_rates: bool,
    pub slippage_pct_set: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewBasis<'a> {
    pub capital_paise: Option<i64>,
    pub risk_free_rates: &'a [RateUsed],
    pub sessions_per_year: Option<f64>,
    pub benchmark_sharpe: Option<f64>,
    pub trades_index: bool,
    pub charges_by_component: ComponentTotals,
    pub intraday_max_drawdown: Metric,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Metrics {
    pub gross_pnl: Metric,
    pub net_pnl: Metric,
    pub slippage_measured: Metric,
    pub slippage_pct: Metric,
    pub charges: Metric,
    pub charges_by_component: Measured<ComponentTotals>,
    pub net_pnl_per_lot: Metric,
    pub pnl_by_week: Measured<Periods>,
    pub pnl_by_month: Measured<Periods>,
    pub trades: Metric,
    pub days_total: Metric,
    pub days_traded: Metric,
    pub pi: Metric,
    pub win_rate: Metric,
    pub avg_win: Metric,
    pub avg_loss: Metric,
    pub payoff_ratio: Metric,
    pub profit_factor: Metric,
    pub expectancy_trade: Metric,
    pub expectancy_day: Metric,
    pub largest_win_trade: Metric,
    pub largest_loss_trade: Metric,
    pub sqn: Metric,
    pub best_day: Metric,
    pub worst_day: Metric,
    pub avg_day: Metric,
    pub win_days_share: Metric,
    pub intraday_worst: Metric,
    pub max_drawdown: Metric,
    pub max_drawdown_trading_days: Metric,
    pub max_drawdown_calendar_days: Metric,
    pub time_under_water: Metric,
    pub drawdowns_top5: Measured<Vec<DrawdownRow>>,
    pub intraday_max_drawdown: Metric,
    pub sharpe: Metric,
    pub sharpe_lo: Metric,
    pub sortino: Metric,
    pub calmar: Metric,
    pub omega_0: Metric,
    pub gain_to_pain: Metric,
    pub recovery_factor: Metric,
    pub ulcer_performance: Metric,
    pub ulcer_index: Metric,
    pub t_stat_nw: Metric,
    pub sharpe_se_lo: Metric,
    pub sharpe_se_mo: Metric,
    pub psr_0: Metric,
    #[serde(default = "kept_before_the_benchmark")]
    pub psr_benchmark: Metric,
    pub min_trl: Metric,
    pub win_rate_ci: Metric,
    pub mc_max_drawdown_p50: Metric,
    pub mc_max_drawdown_p95: Metric,
    pub mc_loss_streak_p95: Metric,
    pub var_95: Metric,
    pub var_99: Metric,
    pub es_95: Metric,
    pub es_99: Metric,
    pub cf_var_95: Metric,
    pub tail_ratio: Metric,
    pub skew: Metric,
    pub excess_kurtosis: Metric,
    pub jarque_bera_p: Metric,
    pub streak_win_trades: Metric,
    pub streak_loss_trades: Metric,
    pub streak_win_days: Metric,
    pub streak_loss_days: Metric,
    pub runs_test_p: Metric,
    pub edge_ratio: Metric,
    pub avg_holding_seconds: Metric,
    pub cost_share_of_gross: Metric,
    pub cost_per_trade: Metric,
    pub corr_index_oc: Metric,
    pub corr_vix_change: Metric,
    pub beta_index: Metric,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trades_dropped: Option<usize>,
    #[serde(default = "legs_before_positions")]
    pub legs: Metric,
    #[serde(default)]
    pub trades_counted: TradeUnit,
}

fn kept_before_the_benchmark() -> Metric {
    Metric::needs_benchmark(0, Unit::Ratio)
}

fn legs_before_positions() -> Metric {
    Metric::new(None, 0, Unit::Count)
}

pub fn compute(
    days: &[ViewDay],
    positions: &Positions,
    facts: ViewFacts,
    basis: ViewBasis<'_>,
) -> Metrics {
    let series = series(days);
    let n = series.len();
    let traded = days_traded(&series);
    let drawdown = max_drawdown(&series);
    let edge = counted(&series, positions, facts.slippage_pct_set);
    let daily = day_figures(&series, days, basis.sessions_per_year);
    let capital = capital_figures(
        &series,
        basis.capital_paise,
        basis.risk_free_rates,
        basis.sessions_per_year,
        basis.benchmark_sharpe,
    );
    let cost_facts = CostFacts {
        fills: facts.fills,
        trades: positions.rows.len(),
        lots: positions.lots,
        slippage_pct_set: facts.slippage_pct_set,
    };
    let costs = cost_figures(&series, cost_facts, basis.charges_by_component);
    let benchmark = benchmark_figures(days, basis.trades_index);
    let slippage_pct = if facts.slippage_pct_set {
        total(&series, |day| day.pct_slippage, facts.fills)
    } else {
        Metric::paise(None, facts.fills)
    };
    let mut labels = labels(facts);
    if basis.capital_paise.is_some() && !capital.rate_deducted {
        labels.push(SHARPE_OF_PNL.to_string());
    }
    Metrics {
        gross_pnl: total(&series, |day| day.gross_pnl, n),
        net_pnl: total(&series, |day| day.net_pnl, n),
        slippage_measured: total(&series, |day| day.spread_slippage, facts.fills),
        slippage_pct,
        charges: total(&series, |day| day.charges, facts.fills),
        charges_by_component: costs.charges_by_component,
        net_pnl_per_lot: edge.net_pnl_per_lot,
        pnl_by_week: daily.pnl_by_week,
        pnl_by_month: daily.pnl_by_month,
        trades: edge.trades,
        days_total: Metric::count(n, n),
        days_traded: Metric::count(traded, n),
        pi: Metric::ratio(traded, n),
        win_rate: edge.win_rate,
        avg_win: edge.avg_win,
        avg_loss: edge.avg_loss,
        payoff_ratio: edge.payoff_ratio,
        profit_factor: edge.profit_factor,
        expectancy_trade: edge.expectancy_trade,
        expectancy_day: daily.expectancy_day,
        largest_win_trade: edge.largest_win_trade,
        largest_loss_trade: edge.largest_loss_trade,
        sqn: edge.sqn,
        best_day: extreme_day(&series, true),
        worst_day: extreme_day(&series, false),
        avg_day: daily.avg_day,
        win_days_share: daily.win_days_share,
        intraday_worst: daily.intraday_worst,
        max_drawdown: drawdown.depth,
        max_drawdown_trading_days: drawdown.trading_days,
        max_drawdown_calendar_days: drawdown.calendar_days,
        time_under_water: daily.time_under_water,
        drawdowns_top5: daily.drawdowns_top5,
        intraday_max_drawdown: basis.intraday_max_drawdown,
        sharpe: capital.sharpe,
        sharpe_lo: capital.sharpe_lo,
        sortino: capital.sortino,
        calmar: daily.calmar,
        omega_0: daily.omega_0,
        gain_to_pain: daily.gain_to_pain,
        recovery_factor: daily.recovery_factor,
        ulcer_performance: capital.ulcer_performance,
        ulcer_index: capital.ulcer_index,
        t_stat_nw: daily.t_stat_nw,
        sharpe_se_lo: capital.sharpe_se_lo,
        sharpe_se_mo: capital.sharpe_se_mo,
        psr_0: capital.psr_0,
        psr_benchmark: capital.psr_benchmark,
        min_trl: capital.min_trl,
        win_rate_ci: edge.win_rate_ci,
        mc_max_drawdown_p50: edge.mc_max_drawdown_p50,
        mc_max_drawdown_p95: edge.mc_max_drawdown_p95,
        mc_loss_streak_p95: edge.mc_loss_streak_p95,
        var_95: daily.var_95,
        var_99: daily.var_99,
        es_95: daily.es_95,
        es_99: daily.es_99,
        cf_var_95: daily.cf_var_95,
        tail_ratio: daily.tail_ratio,
        skew: daily.skew,
        excess_kurtosis: daily.excess_kurtosis,
        jarque_bera_p: daily.jarque_bera_p,
        streak_win_trades: edge.streak_win_trades,
        streak_loss_trades: edge.streak_loss_trades,
        streak_win_days: daily.streak_win_days,
        streak_loss_days: daily.streak_loss_days,
        runs_test_p: edge.runs_test_p,
        edge_ratio: edge.edge_ratio,
        avg_holding_seconds: edge.avg_holding_seconds,
        cost_share_of_gross: costs.cost_share_of_gross,
        cost_per_trade: edge.cost_per_trade,
        corr_index_oc: benchmark.corr_index_oc,
        corr_vix_change: benchmark.corr_vix_change,
        beta_index: benchmark.beta_index,
        labels,
        trades_dropped: None,
        legs: edge.legs,
        trades_counted: edge.trades_counted,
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/full.rs"]
mod full_tests;

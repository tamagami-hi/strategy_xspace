use super::{Cause, EXIT_PRICE, GROSS_PNL, MEASURED_SLIPPAGE};
use crate::results::fills::COMPONENTS;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    DayNet,
    DayGross,
    Charges,
    Components,
    Costs,
    CostShare,
    TradeNet,
    Holding,
    Slippage,
}

impl Basis {
    fn reaches(self, part: &str) -> bool {
        let charge = COMPONENTS.contains(&part);
        let (gross, exit, seen) = (
            part == GROSS_PNL,
            part == EXIT_PRICE,
            part == MEASURED_SLIPPAGE,
        );
        match self {
            Self::DayNet => charge || gross,
            Self::DayGross => gross,
            Self::Charges | Self::Components => charge,
            Self::Costs => charge || seen,
            Self::CostShare => charge || seen || gross,
            Self::TradeNet => charge || exit,
            Self::Holding => exit,
            Self::Slippage => seen,
        }
    }
}

const DAY_NET: [&str; 44] = [
    "net_pnl",
    "net_pnl_per_lot",
    "pnl_by_week",
    "pnl_by_month",
    "best_day",
    "worst_day",
    "avg_day",
    "win_days_share",
    "expectancy_day",
    "max_drawdown",
    "max_drawdown_trading_days",
    "max_drawdown_calendar_days",
    "time_under_water",
    "drawdowns_top5",
    "intraday_max_drawdown",
    "sharpe",
    "sharpe_lo",
    "sortino",
    "calmar",
    "omega_0",
    "gain_to_pain",
    "recovery_factor",
    "ulcer_performance",
    "ulcer_index",
    "t_stat_nw",
    "sharpe_se_lo",
    "sharpe_se_mo",
    "psr_0",
    "psr_benchmark",
    "min_trl",
    "var_95",
    "var_99",
    "es_95",
    "es_99",
    "cf_var_95",
    "tail_ratio",
    "skew",
    "excess_kurtosis",
    "jarque_bera_p",
    "streak_win_days",
    "streak_loss_days",
    "corr_index_oc",
    "corr_vix_change",
    "beta_index",
];

const TRADE_NET: [&str; 16] = [
    "win_rate",
    "avg_win",
    "avg_loss",
    "payoff_ratio",
    "profit_factor",
    "expectancy_trade",
    "largest_win_trade",
    "largest_loss_trade",
    "sqn",
    "win_rate_ci",
    "mc_max_drawdown_p50",
    "mc_max_drawdown_p95",
    "mc_loss_streak_p95",
    "streak_win_trades",
    "streak_loss_trades",
    "runs_test_p",
];

const ONE_EACH: [(&str, Basis); 7] = [
    ("gross_pnl", Basis::DayGross),
    ("charges", Basis::Charges),
    ("charges_by_component", Basis::Components),
    ("cost_per_trade", Basis::Costs),
    ("cost_share_of_gross", Basis::CostShare),
    ("avg_holding_seconds", Basis::Holding),
    ("slippage_measured", Basis::Slippage),
];

pub const UNATTRIBUTED: [&str; 11] = [
    "slippage_pct",
    "trades",
    "legs",
    "trades_counted",
    "days_total",
    "days_traded",
    "pi",
    "intraday_worst",
    "edge_ratio",
    "labels",
    "trades_dropped",
];

pub fn basis_of(key: &str) -> Option<Basis> {
    if DAY_NET.contains(&key) {
        return Some(Basis::DayNet);
    }
    if TRADE_NET.contains(&key) {
        return Some(Basis::TradeNet);
    }
    ONE_EACH
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, basis)| *basis)
}

enum Open<'a> {
    Whole,
    Parts(Vec<&'a str>),
}

impl Open<'_> {
    fn admits(&self, part: &str) -> bool {
        match self {
            Self::Whole => true,
            Self::Parts(parts) => parts.contains(&part),
        }
    }
}

fn open_of(metric: &Value) -> Option<Open<'_>> {
    if metric.get("needs").is_some_and(|needs| !needs.is_null()) {
        return None;
    }
    match metric.get("value")? {
        Value::Null => Some(Open::Whole),
        Value::Object(parts) => {
            let open: Vec<&str> = parts
                .iter()
                .filter(|(_, value)| value.is_null())
                .map(|(name, _)| name.as_str())
                .collect();
            (!open.is_empty()).then_some(Open::Parts(open))
        }
        _ => None,
    }
}

pub fn attributed(metrics: &Value, causes: &[Cause]) -> BTreeMap<String, Vec<usize>> {
    let Some(stored) = metrics.as_object() else {
        return BTreeMap::new();
    };
    stored
        .iter()
        .filter_map(|(key, metric)| {
            let basis = basis_of(key)?;
            let open = open_of(metric)?;
            let named: Vec<usize> = causes
                .iter()
                .enumerate()
                .filter(|(_, cause)| basis.reaches(cause.part) && open.admits(cause.part))
                .map(|(place, _)| place)
                .collect();
            (!named.is_empty()).then(|| (key.clone(), named))
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/unknowns/basis.rs"]
mod tests;

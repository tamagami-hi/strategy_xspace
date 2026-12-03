use super::cost_figures::{ComponentTotals, CostFacts, cost_figures};
use super::days::SeriesDay;
use super::positions::Positions;
use super::trade_figures::trade_figures;
use super::trades::position_metrics;
use super::value::Metric;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const TRADES_COUNTED: &str = "trades_counted";
const UNIT_KEYS: [&str; 2] = ["legs", TRADES_COUNTED];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeUnit {
    #[default]
    Legs,
    Positions,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Counted {
    pub trades: Metric,
    pub legs: Metric,
    pub trades_counted: TradeUnit,
    pub win_rate: Metric,
    pub avg_win: Metric,
    pub avg_loss: Metric,
    pub payoff_ratio: Metric,
    pub profit_factor: Metric,
    pub expectancy_trade: Metric,
    pub largest_win_trade: Metric,
    pub largest_loss_trade: Metric,
    pub sqn: Metric,
    pub win_rate_ci: Metric,
    pub mc_max_drawdown_p50: Metric,
    pub mc_max_drawdown_p95: Metric,
    pub mc_loss_streak_p95: Metric,
    pub streak_win_trades: Metric,
    pub streak_loss_trades: Metric,
    pub runs_test_p: Metric,
    pub edge_ratio: Metric,
    pub avg_holding_seconds: Metric,
    pub cost_per_trade: Metric,
    pub net_pnl_per_lot: Metric,
}

pub fn counted(series: &[SeriesDay], positions: &Positions, slippage_pct_set: bool) -> Counted {
    let by_position = position_metrics(&positions.rows);
    let edge = trade_figures(positions);
    let facts = CostFacts {
        fills: 0,
        trades: positions.rows.len(),
        lots: positions.lots,
        slippage_pct_set,
    };
    let costs = cost_figures(series, facts, ComponentTotals::new());
    Counted {
        trades: by_position.trades,
        legs: Metric::count(positions.legs, positions.legs),
        trades_counted: TradeUnit::Positions,
        win_rate: by_position.win_rate,
        avg_win: by_position.avg_win,
        avg_loss: by_position.avg_loss,
        payoff_ratio: edge.payoff_ratio,
        profit_factor: edge.profit_factor,
        expectancy_trade: edge.expectancy_trade,
        largest_win_trade: edge.largest_win_trade,
        largest_loss_trade: edge.largest_loss_trade,
        sqn: edge.sqn,
        win_rate_ci: edge.win_rate_ci,
        mc_max_drawdown_p50: edge.mc_max_drawdown_p50,
        mc_max_drawdown_p95: edge.mc_max_drawdown_p95,
        mc_loss_streak_p95: edge.mc_loss_streak_p95,
        streak_win_trades: edge.streak_win_trades,
        streak_loss_trades: edge.streak_loss_trades,
        runs_test_p: edge.runs_test_p,
        edge_ratio: edge.edge_ratio,
        avg_holding_seconds: edge.avg_holding_seconds,
        cost_per_trade: costs.cost_per_trade,
        net_pnl_per_lot: costs.net_pnl_per_lot,
    }
}

pub fn is_counted(metrics: &Value) -> bool {
    metrics.get(TRADES_COUNTED).and_then(Value::as_str) == Some("positions")
}

pub fn unit_of(metrics: &Value) -> TradeUnit {
    match is_counted(metrics) {
        true => TradeUnit::Positions,
        false => TradeUnit::Legs,
    }
}

pub fn recounted(stored: &Value, counted: &Counted) -> Result<Value, serde_json::Error> {
    let Value::Object(fresh) = serde_json::to_value(counted)? else {
        return Ok(stored.clone());
    };
    let mut merged: Map<String, Value> = stored.as_object().cloned().unwrap_or_default();
    for (key, value) in fresh {
        if merged.contains_key(&key) || UNIT_KEYS.contains(&key.as_str()) {
            merged.insert(key, value);
        }
    }
    Ok(Value::Object(merged))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/counted.rs"]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Maximise,
    Minimise,
}

use Direction::{Maximise, Minimise};

pub const OBJECTIVES: [(&str, Direction); 25] = [
    ("net_pnl", Maximise),
    ("gross_pnl", Maximise),
    ("net_pnl_per_lot", Maximise),
    ("win_rate", Maximise),
    ("payoff_ratio", Maximise),
    ("profit_factor", Maximise),
    ("expectancy_trade", Maximise),
    ("expectancy_day", Maximise),
    ("sqn", Maximise),
    ("avg_day", Maximise),
    ("win_days_share", Maximise),
    ("max_drawdown", Minimise),
    ("max_drawdown_trading_days", Minimise),
    ("max_drawdown_calendar_days", Minimise),
    ("intraday_max_drawdown", Minimise),
    ("sharpe", Maximise),
    ("sharpe_lo", Maximise),
    ("sortino", Maximise),
    ("calmar", Maximise),
    ("omega_0", Maximise),
    ("gain_to_pain", Maximise),
    ("recovery_factor", Maximise),
    ("ulcer_performance", Maximise),
    ("ulcer_index", Minimise),
    ("psr_0", Maximise),
];

pub const COUNTS_TRADES: [&str; 6] = [
    "net_pnl_per_lot",
    "win_rate",
    "payoff_ratio",
    "profit_factor",
    "expectancy_trade",
    "sqn",
];

pub fn counts_trades(key: &str) -> bool {
    COUNTS_TRADES.contains(&key)
}

pub fn direction_of(key: &str) -> Option<Direction> {
    let found = OBJECTIVES.iter().find(|(name, _)| *name == key);
    found.map(|(_, direction)| *direction)
}

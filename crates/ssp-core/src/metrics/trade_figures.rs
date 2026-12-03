use super::positions::Positions;
use super::stats::excursions::{Excursion, edge_ratio};
use super::stats::inference::clopper_pearson;
use super::stats::monte_carlo::{Sampling, TradeSequencePlan, trade_sequence};
use super::stats::streaks::{longest_streaks, runs_test_p};
use super::stats::trade_edge::{expectancy, payoff_ratio, profit_factor, system_quality_number};
use super::value::{Metric, NANO_PER_PAISA, Unit, Value, nano_to_paise};
use crate::results::positions::Position;

pub const TRADE_SEQUENCE_PATHS: usize = 10_000;
pub const TRADE_SEQUENCE_SEED: u64 = 20_261_104;
const WIN_RATE_CONFIDENCE: f64 = 0.95;
const ONE_UNIT: f64 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub struct TradeFigures {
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
}

pub fn trade_figures(positions: &Positions) -> TradeFigures {
    let trades = positions.rows.as_slice();
    let n = trades.len();
    let known: Option<Vec<i128>> = trades.iter().map(|position| position.net_pnl).collect();
    let nets = known.as_deref();
    let plan = TradeSequencePlan {
        paths: TRADE_SEQUENCE_PATHS,
        seed: TRADE_SEQUENCE_SEED,
        sampling: Sampling::Reshuffle,
    };
    let sequence = nets.and_then(|nets| trade_sequence(nets, plan));
    let streaks = nets.and_then(longest_streaks);
    let count = |found: Option<usize>| {
        let value = found.map(|count| Value::Whole(count as i64));
        Metric::new(value, n, Unit::Count)
    };
    let paise = |nano: Option<f64>| {
        let scaled = nano.map(|value| value / NANO_PER_PAISA as f64);
        Metric::real(scaled, n, Unit::Paise)
    };
    let extreme = |wanted: fn(&i128) -> bool, pick: fn(i128, i128) -> i128| {
        let chosen = nets.and_then(|nets| nets.iter().copied().filter(wanted).reduce(pick));
        Metric::real(chosen.map(nano_to_paise), n, Unit::Paise)
    };
    TradeFigures {
        payoff_ratio: Metric::real(nets.and_then(payoff_ratio), n, Unit::Ratio),
        profit_factor: Metric::real(nets.and_then(profit_factor), n, Unit::Ratio),
        expectancy_trade: paise(nets.and_then(expectancy)),
        largest_win_trade: extreme(|net| *net > 0, i128::max),
        largest_loss_trade: extreme(|net| *net < 0, i128::min),
        sqn: Metric::number(nets.and_then(system_quality_number), n),
        win_rate_ci: win_rate_interval(nets, n),
        mc_max_drawdown_p50: seeded(paise(sequence.map(|found| found.max_drawdown_p50))),
        mc_max_drawdown_p95: seeded(paise(sequence.map(|found| found.max_drawdown_p95))),
        mc_loss_streak_p95: seeded(Metric::real(
            sequence.map(|found| found.loss_streak_p95),
            n,
            Unit::Count,
        )),
        streak_win_trades: count(streaks.map(|found| found.wins)),
        streak_loss_trades: count(streaks.map(|found| found.losses)),
        runs_test_p: Metric::number(nets.and_then(runs_test_p), n),
        edge_ratio: Metric::number(edge_of(trades), n).because(unjoined(positions)),
        avg_holding_seconds: holding(trades),
    }
}

fn seeded(mut metric: Metric) -> Metric {
    if metric.value.is_some() {
        metric.seed = Some(TRADE_SEQUENCE_SEED.to_string());
    }
    metric
}

fn win_rate_interval(nets: Option<&[i128]>, n: usize) -> Metric {
    let wins = nets.map(|nets| nets.iter().filter(|net| **net > 0).count());
    let interval = wins.and_then(|wins| clopper_pearson(wins, n, WIN_RATE_CONFIDENCE));
    let rate = wins
        .filter(|_| interval.is_some())
        .map(|wins| wins as f64 / n as f64);
    let mut metric = Metric::real(rate, n, Unit::Ratio);
    metric.ci = interval.map(|(low, high)| [low, high]);
    metric
}

fn edge_of(trades: &[Position]) -> Option<f64> {
    let excursions: Option<Vec<Excursion>> = trades
        .iter()
        .map(|position| {
            Some(Excursion {
                mae: position.mae?,
                mfe: position.mfe?,
                scale: ONE_UNIT,
            })
        })
        .collect();
    edge_ratio(&excursions?)
}

fn unjoined(positions: &Positions) -> Option<String> {
    let found = positions.unjoined?;
    let count = found.positions;
    let noun = if count == 1 { "position" } else { "positions" };
    Some(format!(
        "the legs' joint open P&L is unknown for {count} {noun}: {}",
        found.reason
    ))
}

fn holding(trades: &[Position]) -> Metric {
    let held: Option<Vec<i64>> = trades
        .iter()
        .map(|position| position.holding_seconds.map(i64::from))
        .collect();
    let average = held
        .filter(|held| !held.is_empty())
        .map(|held| held.iter().sum::<i64>() as f64 / held.len() as f64);
    Metric::real(average, trades.len(), Unit::Seconds)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/trade_figures.rs"]
mod tests;

use super::*;
use crate::metrics::stats::fixture::assert_near;
use crate::metrics::support::one_leg_positions;
use crate::metrics::value::Value;
use crate::results::support::trade;
use crate::results::view::ViewTrade;

const NANO: i128 = 1_000_000_000;

fn viewed(net: Option<i128>, mae: i64, mfe: i64, holding: Option<i32>) -> ViewTrade {
    let mut kept = trade(1);
    kept.net_pnl = net.map(|paise| paise * NANO);
    kept.mae = mae;
    kept.mfe = mfe;
    kept.holding_seconds = holding;
    ViewTrade {
        trade: kept,
        pct_slippage: None,
    }
}

fn four() -> Vec<ViewTrade> {
    vec![
        viewed(Some(46_750), -1_000, 50_000, Some(300)),
        viewed(Some(-83_500), -90_000, 2_000, Some(100)),
        viewed(Some(17_000), -3_000, 18_000, Some(200)),
        viewed(Some(27_000), -2_000, 30_000, Some(600)),
    ]
}

fn real(metric: &Metric) -> Option<f64> {
    match metric.value {
        Some(Value::Real(value)) => Some(value),
        Some(Value::Whole(value)) => Some(value as f64),
        None => None,
    }
}

#[test]
fn the_edge_of_four_trades_worked_by_hand() {
    let found = trade_figures(&one_leg_positions(&four(), 0));
    assert_near(real(&found.payoff_ratio), 30_250.0 / 83_500.0, 1e-12);
    assert_near(real(&found.profit_factor), 90_750.0 / 83_500.0, 1e-12);
    assert_near(real(&found.expectancy_trade), 1_812.5, 1e-9);
    assert_eq!(found.expectancy_trade.unit, Unit::Paise);
    assert_near(real(&found.largest_win_trade), 46_750.0, 1e-9);
    assert_near(real(&found.largest_loss_trade), -83_500.0, 1e-9);
    assert_eq!(found.sqn.n, 4);
    assert_eq!(found.sqn.unit, Unit::Number);
}

#[test]
fn the_edge_ratio_uses_one_unit_for_every_trade() {
    let found = trade_figures(&one_leg_positions(&four(), 0));
    let favourable = (50_000.0 + 2_000.0 + 18_000.0 + 30_000.0) / 4.0;
    let adverse = (1_000.0 + 90_000.0 + 3_000.0 + 2_000.0) / 4.0;
    assert_near(real(&found.edge_ratio), favourable / adverse, 1e-12);
}

#[test]
fn the_average_holding_is_in_seconds_and_one_unknown_makes_it_unknown() {
    let found = trade_figures(&one_leg_positions(&four(), 0));
    assert_near(real(&found.avg_holding_seconds), 300.0, 1e-12);
    assert_eq!(found.avg_holding_seconds.unit, Unit::Seconds);
    let mut trades = four();
    trades.push(viewed(Some(1), 0, 1, None));
    let found = trade_figures(&one_leg_positions(&trades, 0));
    assert_eq!(found.avg_holding_seconds.value, None);
    assert_eq!(found.avg_holding_seconds.n, 5);
}

#[test]
fn the_win_rate_interval_carries_its_rate_and_bounds() {
    let found = trade_figures(&one_leg_positions(&four(), 0));
    assert_near(real(&found.win_rate_ci), 0.75, 1e-15);
    let ci = found.win_rate_ci.ci.expect("an interval");
    assert!(ci[0] < 0.75 && 0.75 < ci[1], "{ci:?}");
    assert_eq!(found.win_rate_ci.unit, Unit::Ratio);
}

#[test]
fn the_trade_sequence_says_its_seed() {
    let found = trade_figures(&one_leg_positions(&four(), 0));
    let seed = TRADE_SEQUENCE_SEED.to_string();
    assert_eq!(
        found.mc_max_drawdown_p50.seed.as_deref(),
        Some(seed.as_str())
    );
    assert_eq!(
        found.mc_max_drawdown_p95.seed.as_deref(),
        Some(seed.as_str())
    );
    assert_eq!(
        found.mc_loss_streak_p95.seed.as_deref(),
        Some(seed.as_str())
    );
    assert_eq!(found.mc_loss_streak_p95.unit, Unit::Count);
    assert_eq!(found.mc_max_drawdown_p50.unit, Unit::Paise);
}

#[test]
fn streaks_and_the_runs_test_read_the_trades_in_order() {
    let found = trade_figures(&one_leg_positions(&four(), 0));
    assert_eq!(found.streak_win_trades, Metric::count(2, 4));
    assert_eq!(found.streak_loss_trades, Metric::count(1, 4));
    assert_eq!(found.runs_test_p.n, 4);
}

#[test]
fn one_unknown_trade_leaves_everything_resting_on_it_unknown() {
    let mut trades = four();
    trades.push(viewed(None, 0, 0, Some(5)));
    let found = trade_figures(&one_leg_positions(&trades, 0));
    for metric in [
        &found.payoff_ratio,
        &found.profit_factor,
        &found.expectancy_trade,
        &found.largest_win_trade,
        &found.largest_loss_trade,
        &found.sqn,
        &found.win_rate_ci,
        &found.mc_max_drawdown_p50,
        &found.streak_win_trades,
        &found.streak_loss_trades,
        &found.runs_test_p,
    ] {
        assert_eq!(metric.value, None);
        assert_eq!(metric.n, 5);
    }
    assert_eq!(found.win_rate_ci.ci, None);
    assert_eq!(found.mc_max_drawdown_p50.seed, None);
}

#[test]
fn no_trades_are_unknown_never_zero() {
    let found = trade_figures(&one_leg_positions(&[], 0));
    assert_eq!(found.expectancy_trade.value, None);
    assert_eq!(found.largest_win_trade.value, None);
    assert_eq!(found.streak_win_trades.value, None);
    assert_eq!(found.edge_ratio.value, None);
    assert_eq!(found.avg_holding_seconds.value, None);
    assert_eq!(found.avg_holding_seconds.n, 0);
}

#[test]
fn a_run_of_winners_has_no_largest_loss() {
    let found = trade_figures(&one_leg_positions(
        &[
            viewed(Some(5), 0, 5, Some(1)),
            viewed(Some(7), 0, 7, Some(1)),
        ],
        0,
    ));
    assert_eq!(found.largest_loss_trade.value, None);
    assert_near(real(&found.largest_win_trade), 7.0, 1e-9);
}

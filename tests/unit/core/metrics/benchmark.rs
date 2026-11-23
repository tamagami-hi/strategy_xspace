use super::*;
use crate::metrics::stats::fixture::assert_near;
use crate::metrics::support::traded;
use crate::metrics::value::Value;
use crate::results::support::trade;
use time::macros::date;

fn marked(day: u8, net: i64, spot: Option<(i64, i64)>, vix: Option<(i64, i64)>) -> ViewDay {
    let date = date!(2026 - 08 - 03) + time::Duration::days(i64::from(day));
    let mut view = traded(date, net, 0, 0, 0);
    view.day.spot_open = spot.map(|pair| pair.0);
    view.day.spot_close = spot.map(|pair| pair.1);
    view.day.vix_open = vix.map(|pair| pair.0);
    view.day.vix_close = vix.map(|pair| pair.1);
    view
}

fn days() -> Vec<ViewDay> {
    vec![
        marked(0, 100, Some((100, 101)), Some((1_500, 1_510))),
        marked(1, 300, Some((100, 102)), Some((1_500, 1_530))),
        marked(2, 200, Some((100, 103)), Some((1_500, 1_520))),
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
fn the_index_figures_worked_by_hand() {
    let found = benchmark_figures(&days(), true);
    assert_near(real(&found.corr_index_oc), 0.5, 1e-12);
    assert_near(real(&found.beta_index), 5_000.0, 1e-8);
    assert_near(real(&found.corr_vix_change), 1.0, 1e-12);
    assert_eq!(found.corr_index_oc.n, 3);
    assert_eq!(found.beta_index.unit, Unit::Number);
}

#[test]
fn another_underlying_has_no_index_figures() {
    let found = benchmark_figures(&days(), false);
    assert_eq!(found.corr_index_oc.value, None);
    assert_eq!(found.corr_vix_change.value, None);
    assert_eq!(found.beta_index.value, None);
    assert_eq!(found.beta_index.n, 3);
}

#[test]
fn a_strategy_flat_on_every_day_has_no_beta_and_no_correlation() {
    let mut days = days();
    for view in &mut days {
        view.day.net_pnl = Some(0);
    }
    let found = benchmark_figures(&days, true);
    assert_eq!(found.corr_index_oc.value, None);
    assert_eq!(found.beta_index.value, None);
}

#[test]
fn a_day_without_its_spot_is_left_out_of_the_pairs() {
    let mut days = days();
    days.push(marked(3, 900, None, Some((1_500, 1_540))));
    days.push(marked(4, 400, Some((100, 104)), None));
    let found = benchmark_figures(&days, true);
    assert_eq!(found.corr_index_oc.n, 4);
    assert_eq!(found.corr_vix_change.n, 4);
}

#[test]
fn a_filtered_day_counts_as_flat() {
    let mut days = days();
    days.push(marked(3, 900, Some((100, 100)), Some((1_500, 1_500))));
    days[3].kept = false;
    let found = benchmark_figures(&days, true);
    let pnl = [100.0, 300.0, 200.0, 0.0];
    let moves = [0.01, 0.02, 0.03, 0.0];
    let expected = crate::metrics::stats::relation::correlation(&pnl, &moves);
    assert_near(real(&found.corr_index_oc), expected.expect("known"), 1e-12);
}

#[test]
fn a_kept_day_of_unknown_net_makes_every_figure_unknown() {
    let mut days = days();
    days.push(marked(3, 0, Some((100, 104)), Some((1_500, 1_540))));
    days[3].day.net_pnl = None;
    let found = benchmark_figures(&days, true);
    assert_eq!(found.corr_index_oc.value, None);
    assert_eq!(found.corr_vix_change.value, None);
    assert_eq!(found.beta_index.value, None);
    assert_eq!(found.beta_index.n, 4);
}

#[test]
fn a_removed_day_of_unknown_net_changes_nothing() {
    let mut days = days();
    days.push(marked(3, 0, Some((100, 100)), Some((1_500, 1_500))));
    days[3].day.net_pnl = None;
    days[3].kept = false;
    let found = benchmark_figures(&days, true);
    assert!(found.corr_index_oc.value.is_some());
    assert_eq!(found.beta_index.n, 4);
}

#[test]
fn a_view_on_the_index_is_told_by_the_trades_it_kept() {
    let kept = |trade| ViewTrade {
        trade,
        pct_slippage: None,
    };
    let mut banks = trade(1);
    banks.underlying = "BANKNIFTY".to_string();
    assert!(trades_the_index(&[kept(trade(1)), kept(trade(2))]));
    assert!(!trades_the_index(&[kept(trade(1)), kept(banks)]));
    assert!(!trades_the_index(&[]));
}

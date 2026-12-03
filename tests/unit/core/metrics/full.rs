use super::*;
use crate::metrics::stats::fixture::{
    assert_reference, capital, close, days as fixture_days, expected, floats_named, series,
    trade_nets,
};
use crate::metrics::support::{
    one_leg_positions, traded, view_day, without_position_keys, without_psr_benchmark,
};
use crate::metrics::trade_figures::{TRADE_SEQUENCE_PATHS, TRADE_SEQUENCE_SEED};
use crate::metrics::value::Value;
use crate::results::daily::DayStatus;
use crate::results::json::write_json;
use crate::results::support::trade;
use crate::results::view::ViewTrade;
use serde_json::Value as Json;
use time::macros::date;

const NANO: i128 = 1_000_000_000;
const SPOT_OPEN: i64 = 100_000_000;
const VIX_OPEN: i64 = 100_000;
const VIX_SCALE: f64 = 10_000.0;

fn rows() -> [RateUsed; 2] {
    [
        RateUsed {
            id: 1,
            effective_from: date!(2026 - 07 - 01),
            rate_ppb: 52_500_000,
        },
        RateUsed {
            id: 2,
            effective_from: date!(2026 - 08 - 07),
            rate_ppb: 50_000_000,
        },
    ]
}

fn view_days() -> Vec<ViewDay> {
    let index = floats_named("benchmark");
    let vix = floats_named("vix_change");
    fixture_days()
        .into_iter()
        .enumerate()
        .map(|(place, day)| {
            let mut view = if day.net == 0 {
                view_day(day.date, DayStatus::NoTrade, None)
            } else {
                traded(day.date, day.net, 0, 0, 0)
            };
            view.day.spot_open = Some(SPOT_OPEN);
            view.day.spot_close =
                Some(SPOT_OPEN + (index[place] * SPOT_OPEN as f64).round() as i64);
            view.day.vix_open = Some(VIX_OPEN);
            view.day.vix_close = Some(VIX_OPEN + (vix[place] * VIX_SCALE).round() as i64);
            view
        })
        .collect()
}

fn view_trades() -> Vec<ViewTrade> {
    let all = series();
    let listed = all["trades"].as_array().expect("trades");
    trade_nets()
        .into_iter()
        .zip(listed)
        .enumerate()
        .map(|(place, (net, listed))| {
            let mut kept = trade(place as u32 + 1);
            kept.net_pnl = Some(net * NANO);
            kept.mae = listed["mae"].as_i64().expect("a mae");
            kept.mfe = listed["mfe"].as_i64().expect("a mfe");
            ViewTrade {
                trade: kept,
                pct_slippage: None,
            }
        })
        .collect()
}

fn computed() -> Metrics {
    let days = view_days();
    let first = days[0].day.date;
    let last = days[days.len() - 1].day.date;
    let calendar = (last - first).whole_days() + 1;
    let rows = rows();
    compute(
        &days,
        &one_leg_positions(&view_trades(), 97),
        ViewFacts {
            fills: 194,
            brokerage_plan: true,
            unverified_rates: false,
            slippage_pct_set: false,
        },
        ViewBasis {
            capital_paise: Some(capital()),
            benchmark_sharpe: None,
            risk_free_rates: &rows,
            sessions_per_year: Some(days.len() as f64 * 365.25 / calendar as f64),
            trades_index: true,
            charges_by_component: ComponentTotals::new(),
            intraday_max_drawdown: Metric::paise(None, 0),
        },
    )
}

const KEPT_METRICS: &str = include_str!("../../../fixtures/examples/metrics/kept-metrics.json");
#[test]
fn with_no_benchmark_metrics_json_is_the_kept_file_byte_for_byte_but_for_the_new_keys() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(METRICS_FILE);
    write_json(&path, &computed()).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(!KEPT_METRICS.contains("psr_benchmark"));
    assert!(!KEPT_METRICS.contains("trades_counted"));
    let kept = without_position_keys(&without_psr_benchmark(&written));
    assert_eq!(kept, KEPT_METRICS);
    assert!(written.contains("\"trades_counted\": \"positions\""));
}

fn real(metric: &Metric) -> Option<f64> {
    match metric.value {
        Some(Value::Real(value)) => Some(value),
        Some(Value::Whole(value)) => Some(value as f64),
        None => None,
    }
}

#[test]
fn the_ratios_match_their_references() {
    let found = computed();
    for (key, metric) in [
        ("sharpe", &found.sharpe),
        ("sharpe_lo", &found.sharpe_lo),
        ("sortino", &found.sortino),
        ("calmar", &found.calmar),
        ("omega_0", &found.omega_0),
        ("gain_to_pain", &found.gain_to_pain),
        ("recovery_factor", &found.recovery_factor),
        ("ulcer_index", &found.ulcer_index),
        ("ulcer_performance", &found.ulcer_performance),
        ("time_under_water", &found.time_under_water),
    ] {
        assert_reference("ratios", key, real(metric));
    }
    assert!(!found.labels.iter().any(|label| label == SHARPE_OF_PNL));
}

#[test]
fn the_inference_matches_its_references() {
    let found = computed();
    assert_reference("inference", "newey_west_t", real(&found.t_stat_nw));
    assert_reference("inference", "sharpe_se_lo", real(&found.sharpe_se_lo));
    assert_reference("inference", "sharpe_se_mo", real(&found.sharpe_se_mo));
    assert_reference("inference", "psr_0", real(&found.psr_0));
    assert_reference("inference", "min_trl", real(&found.min_trl));
}

#[test]
fn the_tail_and_the_benchmark_match_their_references() {
    let found = computed();
    for (key, metric) in [
        ("var_95", &found.var_95),
        ("var_99", &found.var_99),
        ("es_95", &found.es_95),
        ("es_99", &found.es_99),
        ("cf_var_95", &found.cf_var_95),
        ("tail_ratio", &found.tail_ratio),
        ("skew", &found.skew),
        ("excess_kurtosis", &found.excess_kurtosis),
        ("jarque_bera_p", &found.jarque_bera_p),
        ("corr_index_oc", &found.corr_index_oc),
        ("corr_vix_change", &found.corr_vix_change),
        ("beta_index", &found.beta_index),
    ] {
        assert_reference("tail", key, real(metric));
    }
}

#[test]
fn the_trades_match_their_references() {
    let found = computed();
    for (key, metric) in [
        ("payoff_ratio", &found.payoff_ratio),
        ("profit_factor", &found.profit_factor),
        ("expectancy", &found.expectancy_trade),
        ("sqn", &found.sqn),
        ("edge_ratio_one_unit", &found.edge_ratio),
        ("runs_test_p", &found.runs_test_p),
        ("streak_win_trades", &found.streak_win_trades),
        ("streak_loss_trades", &found.streak_loss_trades),
    ] {
        assert_reference("trades", key, real(metric));
    }
    let ci = found.win_rate_ci.ci.expect("an interval");
    assert_reference("trades", "win_rate_ci_lo", Some(ci[0]));
    assert_reference("trades", "win_rate_ci_hi", Some(ci[1]));
}

#[test]
fn the_days_match_their_references() {
    let found = computed();
    assert_reference("days", "streak_win_days", real(&found.streak_win_days));
    assert_reference("days", "streak_loss_days", real(&found.streak_loss_days));
    let all = expected();
    let months = found.pnl_by_month.value.expect("months");
    for row in all["days"]["months"].as_array().expect("months") {
        let key = format!("{}-{:02}", row[0], row[1].as_u64().expect("a month"));
        assert_eq!(months.get(&key).copied(), row[2].as_i64());
    }
    let weeks = found.pnl_by_week.value.expect("weeks");
    assert_eq!(
        weeks.len(),
        all["days"]["weeks"].as_array().expect("weeks").len()
    );
    for row in all["days"]["weeks"].as_array().expect("weeks") {
        let key = format!("{}-W{:02}", row[0], row[1].as_u64().expect("a week"));
        assert_eq!(weeks.get(&key).copied(), row[2].as_i64());
    }
}

#[test]
fn the_five_deepest_episodes_match_the_walked_fixture() {
    let found = computed();
    let rows = found.drawdowns_top5.value.expect("episodes");
    let all = expected();
    let mut wanted: Vec<&Json> = all["days"]["episodes"]
        .as_array()
        .expect("episodes")
        .iter()
        .collect();
    wanted.sort_by_key(|episode| -episode["depth"].as_i64().expect("a depth"));
    assert_eq!(rows.len(), 5);
    for (row, want) in rows.iter().zip(wanted) {
        assert_eq!(Some(row.depth), want["depth"].as_i64());
        assert_eq!(
            Some(i64::from(row.trading_days)),
            want["trading_days"].as_i64()
        );
        assert_eq!(
            Some(i64::from(row.calendar_days)),
            want["calendar_days"].as_i64()
        );
        assert_eq!(row.censored, want["recovery"].is_null());
    }
}

#[test]
fn the_trade_sequence_matches_the_python_walk() {
    let found = computed();
    let all = expected();
    let block = &all["monte_carlo"];
    assert_eq!(block["report_seed"].as_u64(), Some(TRADE_SEQUENCE_SEED));
    assert_eq!(
        block["report_paths"].as_u64(),
        Some(TRADE_SEQUENCE_PATHS as u64)
    );
    let wanted = |key: &str| block["report"][key].as_f64().expect("a number");
    let near = |metric: &Metric, want: f64| {
        let value = real(metric).expect("a value");
        assert!(close(value, want, 1e-9), "{value} against {want}");
    };
    near(&found.mc_max_drawdown_p50, wanted("max_drawdown_p50"));
    near(&found.mc_max_drawdown_p95, wanted("max_drawdown_p95"));
    near(&found.mc_loss_streak_p95, wanted("loss_streak_p95"));
}

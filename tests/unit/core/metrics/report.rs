use super::*;
use crate::metrics::support::one_leg_positions;
use crate::metrics::support::{traded, view_day};
use crate::metrics::value::{Episode, Needs, Value};
use crate::results::daily::DayStatus;
use crate::results::json::{read_json, write_json};
use crate::results::support::trade;
use crate::results::view::ViewTrade;
use time::macros::date;

const NANO: i128 = 1_000_000_000;
const TABLE_KEYS: [&str; 75] = [
    "gross_pnl",
    "net_pnl",
    "slippage_measured",
    "slippage_pct",
    "charges",
    "charges_by_component",
    "net_pnl_per_lot",
    "pnl_by_week",
    "pnl_by_month",
    "trades",
    "days_total",
    "days_traded",
    "pi",
    "win_rate",
    "avg_win",
    "avg_loss",
    "payoff_ratio",
    "profit_factor",
    "expectancy_trade",
    "expectancy_day",
    "largest_win_trade",
    "largest_loss_trade",
    "sqn",
    "best_day",
    "worst_day",
    "avg_day",
    "win_days_share",
    "intraday_worst",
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
    "win_rate_ci",
    "mc_max_drawdown_p50",
    "mc_max_drawdown_p95",
    "mc_loss_streak_p95",
    "var_95",
    "var_99",
    "es_95",
    "es_99",
    "cf_var_95",
    "tail_ratio",
    "skew",
    "excess_kurtosis",
    "jarque_bera_p",
    "streak_win_trades",
    "streak_loss_trades",
    "streak_win_days",
    "streak_loss_days",
    "runs_test_p",
    "edge_ratio",
    "avg_holding_seconds",
    "cost_share_of_gross",
    "cost_per_trade",
    "corr_index_oc",
    "corr_vix_change",
    "beta_index",
    "legs",
];

fn days() -> Vec<ViewDay> {
    vec![
        traded(date!(2026 - 08 - 03), 50_000, 1_000, 250, 3_000),
        traded(date!(2026 - 08 - 04), -80_000, 2_000, 300, 3_200),
        view_day(date!(2026 - 08 - 05), DayStatus::NoTrade, None),
        view_day(date!(2026 - 08 - 07), DayStatus::NoData, None),
        traded(date!(2026 - 08 - 10), 20_000, 500, 100, 2_900),
        traded(date!(2026 - 08 - 11), 30_000, 500, 100, 2_900),
    ]
}

fn trades() -> Vec<ViewTrade> {
    [46_750, -83_500, 17_000, 27_000]
        .into_iter()
        .enumerate()
        .map(|(index, net)| {
            let mut kept = trade(index as u32 + 1);
            kept.net_pnl = Some(net * NANO);
            ViewTrade {
                trade: kept,
                pct_slippage: None,
            }
        })
        .collect()
}

fn basis() -> ViewBasis<'static> {
    ViewBasis {
        capital_paise: None,
        benchmark_sharpe: None,
        risk_free_rates: &[],
        sessions_per_year: Some(250.0),
        trades_index: false,
        charges_by_component: ComponentTotals::new(),
        intraday_max_drawdown: Metric::paise(None, 0),
    }
}

fn facts(plan: bool, unverified: bool, pct: bool) -> ViewFacts {
    ViewFacts {
        fills: 8,
        brokerage_plan: plan,
        unverified_rates: unverified,
        slippage_pct_set: pct,
    }
}

#[test]
fn the_thin_slice_s_keys_are_worked_by_hand() {
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(true, false, true),
        basis(),
    );
    let value = |metric: &Metric| metric.value;
    assert_eq!(found.gross_pnl, Metric::paise(Some(20_000), 5));
    assert_eq!(found.slippage_measured, Metric::paise(Some(4_000), 8));
    assert_eq!(found.slippage_pct, Metric::paise(Some(750), 8));
    assert_eq!(found.charges, Metric::paise(Some(12_000), 8));
    assert_eq!(found.net_pnl, Metric::paise(Some(7_250), 5));
    assert_eq!(found.trades, Metric::count(4, 4));
    assert_eq!(found.days_total, Metric::count(5, 5));
    assert_eq!(found.days_traded, Metric::count(4, 5));
    assert_eq!(value(&found.pi), Some(Value::Real(0.8)));
    assert_eq!(value(&found.win_rate), Some(Value::Real(0.75)));
    assert_eq!(value(&found.avg_win), Some(Value::Real(30_250.0)));
    assert_eq!(found.avg_win.n, 3);
    assert_eq!(value(&found.avg_loss), Some(Value::Real(-83_500.0)));
    assert_eq!(value(&found.best_day), Some(Value::Whole(46_750)));
    assert_eq!(found.best_day.date, Some(date!(2026 - 08 - 03)));
    assert_eq!(value(&found.worst_day), Some(Value::Whole(-83_500)));
    assert_eq!(value(&found.max_drawdown), Some(Value::Whole(83_500)));
    assert_eq!(
        found.max_drawdown.episode,
        Some(Episode {
            start: Some(date!(2026 - 08 - 03)),
            trough: date!(2026 - 08 - 04),
            recovery: None,
        })
    );
    assert_eq!(
        value(&found.max_drawdown_trading_days),
        Some(Value::Whole(4))
    );
    assert_eq!(
        value(&found.max_drawdown_calendar_days),
        Some(Value::Whole(8))
    );
    assert_eq!(found.labels, [LIMITS_BEFORE_SLIPPAGE]);
}

#[test]
fn a_run_with_no_brokerage_plan_says_excl_brokerage() {
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(false, false, true),
        basis(),
    );
    assert!(found.labels.iter().any(|label| label == "excl. brokerage"));
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(true, false, true),
        basis(),
    );
    assert!(
        !found
            .labels
            .iter()
            .any(|label| label == EXCLUDING_BROKERAGE)
    );
}

#[test]
fn an_unset_percentage_is_shown_unset_never_as_zero() {
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(true, true, false),
        basis(),
    );
    assert_eq!(found.slippage_pct, Metric::paise(None, 8));
    assert_eq!(found.labels, [UNVERIFIED_RATES, SLIPPAGE_UNSET]);
}

#[test]
fn metrics_kept_with_no_count_of_trades_dropped_read_it_as_unknown() {
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(false, true, false),
        basis(),
    );
    let kept = serde_json::to_value(&found).unwrap();
    assert!(kept.get("trades_dropped").is_none());
    let read: Metrics = serde_json::from_value(kept).unwrap();
    assert_eq!(read.trades_dropped, None);
    let counted = Metrics {
        trades_dropped: Some(0),
        ..found
    };
    assert_eq!(serde_json::to_value(&counted).unwrap()["trades_dropped"], 0);
}

#[test]
fn metrics_kept_before_the_benchmark_read_as_needing_one() {
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(false, true, false),
        basis(),
    );
    let mut kept = serde_json::to_value(&found).unwrap();
    kept.as_object_mut().unwrap().remove("psr_benchmark");
    let read: Metrics = serde_json::from_value(kept).unwrap();
    assert_eq!(read.psr_benchmark.value, None);
    assert_eq!(read.psr_benchmark.needs, Some(Needs::Benchmark));
    assert_eq!(read.psr_benchmark.unit, Unit::Ratio);
    assert_eq!(read.psr_0, found.psr_0);
}

#[test]
fn metrics_json_holds_every_thin_slice_key_and_reads_back() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(METRICS_FILE);
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(false, true, false),
        basis(),
    );
    write_json(&path, &found).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut wanted = TABLE_KEYS.to_vec();
    wanted.extend(["labels", "ssp_schema", "trades_counted"]);
    wanted.sort_unstable();
    assert_eq!(keys, wanted);
    for key in TABLE_KEYS {
        let metric = json[key].as_object().unwrap();
        assert!(metric.contains_key("value"), "{key}");
        assert!(metric.contains_key("n"), "{key}");
        assert!(metric.contains_key("unit"), "{key}");
    }
    assert_eq!(json["net_pnl"]["value"], 7_250);
    assert_eq!(json["max_drawdown_trading_days"]["censored"], true);
    assert_eq!(json["trades_counted"], "positions");
    assert_eq!(json["legs"]["value"], 4);
    assert_eq!(read_json::<Metrics>(&path).unwrap(), found);
}

#[test]
fn metrics_kept_before_positions_read_as_counted_by_legs() {
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(false, true, false),
        basis(),
    );
    let mut kept = serde_json::to_value(&found).unwrap();
    let object = kept.as_object_mut().unwrap();
    object.remove("trades_counted");
    object.remove("legs");
    let read: Metrics = serde_json::from_value(kept).unwrap();
    assert_eq!(read.trades_counted, TradeUnit::Legs);
    assert_eq!(read.legs.value, None);
}

#[test]
fn a_ratio_on_a_run_with_no_capital_is_null_and_says_what_it_needs() {
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(true, false, true),
        basis(),
    );
    let json = serde_json::to_value(&found).unwrap();
    for key in [
        "sharpe",
        "sharpe_lo",
        "sortino",
        "ulcer_index",
        "ulcer_performance",
        "sharpe_se_lo",
        "sharpe_se_mo",
        "psr_0",
        "min_trl",
    ] {
        assert_eq!(json[key]["value"], serde_json::Value::Null, "{key}");
        assert_eq!(json[key]["needs"], "capital", "{key}");
    }
    assert_eq!(json["calmar"]["needs"], serde_json::Value::Null);
    assert!(json["calmar"]["value"].is_number());
    assert_eq!(found.labels, [LIMITS_BEFORE_SLIPPAGE]);
}

#[test]
fn optional_parts_are_written_only_where_they_exist() {
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(true, false, true),
        basis(),
    );
    let json = serde_json::to_value(&found).unwrap();
    let metric = json["net_pnl"].as_object().unwrap();
    let keys: Vec<&str> = metric.keys().map(String::as_str).collect();
    assert_eq!(keys, ["n", "unit", "value"]);
    assert_eq!(json["win_rate_ci"]["ci"].as_array().unwrap().len(), 2);
    assert!(json["mc_loss_streak_p95"]["seed"].is_string());
}

#[test]
fn capital_with_no_rate_in_force_is_labelled_sharpe_of_pnl() {
    let with_capital = ViewBasis {
        capital_paise: Some(10_000_000),
        benchmark_sharpe: None,
        ..basis()
    };
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(true, false, true),
        with_capital,
    );
    assert!(found.sharpe.value.is_some());
    assert!(found.labels.iter().any(|label| label == SHARPE_OF_PNL));
}

#[test]
fn the_daily_close_drawdown_is_left_alone_and_the_path_s_walk_is_taken_as_given() {
    let unknown = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(true, false, true),
        basis(),
    );
    assert_eq!(unknown.intraday_max_drawdown, Metric::paise(None, 0));
    let walked = ViewBasis {
        intraday_max_drawdown: Metric::paise(Some(7), 3),
        ..basis()
    };
    let found = compute(
        &days(),
        &one_leg_positions(&trades(), 8),
        facts(true, false, true),
        walked,
    );
    assert_eq!(found.intraday_max_drawdown, Metric::paise(Some(7), 3));
    assert_eq!(found.max_drawdown, unknown.max_drawdown);
}

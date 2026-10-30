use super::*;
use crate::metrics::support::{traded, view_day};
use crate::metrics::value::{Episode, Value};
use crate::results::daily::DayStatus;
use crate::results::json::{read_json, write_json};
use crate::results::support::trade;
use time::macros::date;

const NANO: i128 = 1_000_000_000;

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
    let found = compute(&days(), &trades(), facts(true, false, true));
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
    let found = compute(&days(), &trades(), facts(false, false, true));
    assert!(found.labels.iter().any(|label| label == "excl. brokerage"));
    let found = compute(&days(), &trades(), facts(true, false, true));
    assert!(
        !found
            .labels
            .iter()
            .any(|label| label == EXCLUDING_BROKERAGE)
    );
}

#[test]
fn an_unset_percentage_is_shown_unset_never_as_zero() {
    let found = compute(&days(), &trades(), facts(true, true, false));
    assert_eq!(found.slippage_pct, Metric::paise(None, 8));
    assert_eq!(found.labels, [UNVERIFIED_RATES, SLIPPAGE_UNSET]);
}

#[test]
fn metrics_json_holds_every_thin_slice_key_and_reads_back() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(METRICS_FILE);
    let found = compute(&days(), &trades(), facts(false, true, false));
    write_json(&path, &found).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "avg_loss",
            "avg_win",
            "best_day",
            "charges",
            "days_total",
            "days_traded",
            "gross_pnl",
            "labels",
            "max_drawdown",
            "max_drawdown_calendar_days",
            "max_drawdown_trading_days",
            "net_pnl",
            "pi",
            "slippage_measured",
            "slippage_pct",
            "ssp_schema",
            "trades",
            "win_rate",
            "worst_day",
        ]
    );
    assert_eq!(json["net_pnl"]["value"], 7_250);
    assert_eq!(json["max_drawdown_trading_days"]["censored"], true);
    assert_eq!(read_json::<Metrics>(&path).unwrap(), found);
}

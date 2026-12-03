use super::*;
use crate::metrics::cost_figures::ComponentTotals;
use crate::metrics::report::{ViewBasis, ViewFacts, compute};
use crate::metrics::support::one_leg_positions;
use crate::metrics::unknowns::{Cause, EXIT_PRICE, GROSS_PNL, MEASURED_SLIPPAGE};
use crate::metrics::value::{Metric, Unit};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::macros::date;

fn every_key() -> Vec<String> {
    let metrics = compute(
        &[],
        &one_leg_positions(&[], 0),
        ViewFacts {
            fills: 0,
            brokerage_plan: true,
            unverified_rates: false,
            slippage_pct_set: false,
        },
        ViewBasis {
            capital_paise: None,
            risk_free_rates: &[],
            sessions_per_year: None,
            benchmark_sharpe: None,
            trades_index: false,
            charges_by_component: ComponentTotals::new(),
            intraday_max_drawdown: Metric::new(None, 0, Unit::Paise),
        },
    );
    let written = serde_json::to_value(metrics).unwrap();
    written.as_object().unwrap().keys().cloned().collect()
}

fn cause(part: &'static str, follows: Option<&'static str>) -> Cause {
    Cause {
        part,
        fills: Some(4),
        trades: 2,
        days: 2,
        first_day: date!(2026 - 10 - 29),
        last_day: date!(2026 - 10 - 30),
        follows,
        no_plan_row: Vec::new(),
        engine: Vec::new(),
    }
}

fn unknown() -> Value {
    json!({ "value": null, "n": 3, "unit": "paise" })
}

fn known() -> Value {
    json!({ "value": 100, "n": 3, "unit": "paise" })
}

fn stored() -> Value {
    json!({
        "net_pnl": unknown(),
        "gross_pnl": known(),
        "charges": unknown(),
        "win_rate": unknown(),
        "avg_holding_seconds": unknown(),
        "slippage_measured": unknown(),
        "cost_per_trade": unknown(),
        "sharpe": { "value": null, "n": 3, "unit": "ratio", "needs": "capital" },
        "profit_factor": unknown(),
        "charges_by_component": {
            "value": { "brokerage": null, "gst": null, "stt": 975 }, "n": 6, "unit": "paise"
        },
        "trades": { "value": 3, "n": 3, "unit": "count" },
        "labels": [],
    })
}

#[test]
fn every_metric_a_view_keeps_has_a_basis_or_is_named_as_having_none() {
    for key in every_key() {
        assert!(
            basis_of(&key).is_some() || UNATTRIBUTED.contains(&key.as_str()),
            "{key} has no basis"
        );
    }
}

#[test]
fn the_index_figures_are_built_on_the_days_net_and_name_what_it_lacks() {
    for key in ["corr_index_oc", "corr_vix_change", "beta_index"] {
        assert_eq!(basis_of(key), Some(Basis::DayNet), "{key}");
    }
    let stored = json!({ "beta_index": unknown(), "corr_index_oc": known() });
    let named = attributed(&stored, &[cause("brokerage", None)]);
    assert_eq!(named, BTreeMap::from([("beta_index".to_string(), vec![0])]));
}

#[test]
fn an_unknown_charge_names_every_unknown_number_built_on_it_and_no_known_one() {
    let causes = [cause("brokerage", None), cause("gst", Some("brokerage"))];
    let named = attributed(&stored(), &causes);
    let expected: BTreeMap<String, Vec<usize>> = [
        "net_pnl",
        "charges",
        "win_rate",
        "cost_per_trade",
        "profit_factor",
        "charges_by_component",
    ]
    .into_iter()
    .map(|key| (key.to_string(), vec![0, 1]))
    .collect();
    assert_eq!(named, expected);
}

#[test]
fn a_component_names_only_its_own_unknown_part() {
    let causes = [cause("brokerage", None), cause("stt", None)];
    let named = attributed(&stored(), &causes);
    assert_eq!(named["charges_by_component"], vec![0]);
    assert_eq!(named["charges"], vec![0, 1]);
}

#[test]
fn an_exit_a_day_and_a_seen_price_each_name_the_numbers_they_reach() {
    let causes = [
        cause(EXIT_PRICE, None),
        cause(GROSS_PNL, None),
        cause(MEASURED_SLIPPAGE, None),
    ];
    let named = attributed(&stored(), &causes);
    assert_eq!(named["win_rate"], vec![0]);
    assert_eq!(named["avg_holding_seconds"], vec![0]);
    assert_eq!(named["net_pnl"], vec![1]);
    assert_eq!(named["slippage_measured"], vec![2]);
    assert_eq!(named["cost_per_trade"], vec![2]);
    assert!(!named.contains_key("charges"));
    assert!(!named.contains_key("gross_pnl"));
}

#[test]
fn a_number_unknown_with_nothing_missing_names_no_cause() {
    let named = attributed(&stored(), &[]);
    assert!(named.is_empty(), "{named:?}");
}

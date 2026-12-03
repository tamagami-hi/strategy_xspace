use super::*;
use crate::metrics::days::series;
use crate::metrics::stats::fixture::assert_near;
use crate::metrics::support::{traded, view_day};
use crate::metrics::value::Value;
use crate::results::daily::DayStatus;
use crate::results::view::ViewDay;
use time::macros::date;

const NANO: i128 = 1_000_000_000;

fn days() -> Vec<ViewDay> {
    vec![
        traded(date!(2026 - 08 - 03), 50_000, 1_000, 250, 3_000),
        traded(date!(2026 - 08 - 04), -80_000, 2_000, 300, 3_200),
        view_day(date!(2026 - 08 - 05), DayStatus::NoTrade, None),
        traded(date!(2026 - 08 - 10), 20_000, 500, 100, 2_900),
        traded(date!(2026 - 08 - 11), 30_000, 500, 100, 2_900),
    ]
}

fn facts(pct: bool) -> CostFacts {
    CostFacts {
        fills: 8,
        trades: 4,
        lots: Some(8),
        slippage_pct_set: pct,
    }
}

fn real(metric: &Metric) -> Option<f64> {
    match metric.value {
        Some(Value::Real(value)) => Some(value),
        Some(Value::Whole(value)) => Some(value as f64),
        None => None,
    }
}

#[test]
fn the_costs_worked_by_hand() {
    let found = cost_figures(&series(&days()), facts(true), ComponentTotals::new());
    assert_near(real(&found.net_pnl_per_lot), 7_250.0 / 8.0, 1e-9);
    assert_eq!(found.net_pnl_per_lot.n, 8);
    assert_near(real(&found.cost_share_of_gross), 16_750.0 / 20_000.0, 1e-12);
    assert_eq!(found.cost_share_of_gross.n, 8);
    assert_near(real(&found.cost_per_trade), 16_750.0 / 4.0, 1e-9);
    assert_eq!(found.cost_per_trade.n, 4);
}

#[test]
fn an_unset_percentage_is_no_cost() {
    let found = cost_figures(&series(&days()), facts(false), ComponentTotals::new());
    assert_near(real(&found.cost_share_of_gross), 16_000.0 / 20_000.0, 1e-12);
}

#[test]
fn a_share_of_a_gross_at_or_below_zero_is_unknown() {
    let losing = [traded(date!(2026 - 08 - 03), -1_000, 10, 0, 100)];
    let found = cost_figures(&series(&losing), facts(false), ComponentTotals::new());
    assert_eq!(found.cost_share_of_gross.value, None);
    assert_near(real(&found.cost_per_trade), 110.0 / 4.0, 1e-9);
}

#[test]
fn no_lots_or_no_trades_are_unknown() {
    let none = CostFacts {
        lots: Some(0),
        trades: 0,
        ..facts(false)
    };
    let found = cost_figures(&series(&days()), none, ComponentTotals::new());
    assert_eq!(found.net_pnl_per_lot.value, None);
    assert_eq!(found.cost_per_trade.value, None);
}

#[test]
fn an_unknown_day_leaves_the_costs_unknown() {
    let mut days = days();
    days[0].day.charges = None;
    let found = cost_figures(&series(&days), facts(false), ComponentTotals::new());
    assert_eq!(found.cost_share_of_gross.value, None);
    assert_eq!(found.cost_per_trade.value, None);
}

#[test]
fn components_are_summed_and_rounded_up_to_the_paisa() {
    let one = ChargeComponents {
        stt: Some(NANO * 3 / 2),
        gst: Some(NANO),
        ..ChargeComponents::default()
    };
    let two = ChargeComponents {
        stt: Some(NANO),
        gst: Some(NANO),
        ..ChargeComponents::default()
    };
    let found = component_totals(&[Some(&one), Some(&two)]);
    assert_eq!(found.get("stt"), Some(&Some(3)));
    assert_eq!(found.get("gst"), Some(&Some(2)));
    assert_eq!(found.get("sebi_fee"), Some(&None));
    assert_eq!(found.len(), 9);
}

#[test]
fn a_fill_with_no_charge_leaves_every_component_unknown() {
    let one = ChargeComponents {
        stt: Some(NANO),
        ..ChargeComponents::default()
    };
    let found = component_totals(&[Some(&one), None]);
    assert!(found.values().all(Option::is_none));
    assert_eq!(found.len(), 9);
}

#[test]
fn no_fills_cost_nothing_in_every_component() {
    let found = component_totals(&[]);
    assert!(found.values().all(|total| *total == Some(0)));
}

#[test]
fn the_component_map_is_carried_with_its_fills() {
    let map = component_totals(&[]);
    let found = cost_figures(&series(&days()), facts(false), map.clone());
    assert_eq!(found.charges_by_component.value, Some(map));
    assert_eq!(found.charges_by_component.n, 8);
}

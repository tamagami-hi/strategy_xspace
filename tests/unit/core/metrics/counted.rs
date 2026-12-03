use super::*;
use crate::metrics::days::series;
use crate::metrics::support::{net_day, one_leg_positions};
use crate::results::support::trade;
use crate::results::view::ViewTrade;
use serde_json::json;
use time::macros::date;

const NANO: i128 = 1_000_000_000;

fn legs() -> Vec<ViewTrade> {
    [500, -200, 300]
        .into_iter()
        .enumerate()
        .map(|(place, net)| {
            let mut kept = trade(place as u32 + 1);
            kept.net_pnl = Some(net * NANO);
            ViewTrade {
                trade: kept,
                pct_slippage: None,
            }
        })
        .collect()
}

#[test]
fn a_view_s_trade_figures_name_their_unit_and_their_legs() {
    let days = [net_day(date!(2026 - 10 - 29), 600)];
    let found = counted(&series(&days), &one_leg_positions(&legs(), 3), false);
    assert_eq!(found.trades_counted, TradeUnit::Positions);
    assert_eq!(found.trades, Metric::count(3, 3));
    assert_eq!(found.legs, Metric::count(3, 3));
    let written = serde_json::to_value(&found).unwrap();
    assert_eq!(written[TRADES_COUNTED], "positions");
    assert!(is_counted(&written));
}

#[test]
fn stored_metrics_counted_by_legs_take_the_position_figures_of_their_own_keys_and_keep_the_rest() {
    let days = [net_day(date!(2026 - 10 - 29), 600)];
    let found = counted(&series(&days), &one_leg_positions(&legs(), 3), false);
    let stored = json!({
        "trades": { "value": 6, "n": 6, "unit": "count" },
        "win_rate": { "value": 0.5, "n": 6, "unit": "ratio" },
        "net_pnl": { "value": 600, "n": 1, "unit": "paise" },
        "labels": ["excl. brokerage"],
    });
    assert!(!is_counted(&stored));
    let merged = recounted(&stored, &found).unwrap();
    assert!(is_counted(&merged));
    assert_eq!(merged["trades"]["value"], 3);
    assert_eq!(merged["legs"]["value"], 3);
    assert_eq!(merged["net_pnl"], stored["net_pnl"]);
    assert_eq!(merged["labels"], stored["labels"]);
    assert_eq!(merged["win_rate"]["n"], 3);
    assert_eq!(merged.get("payoff_ratio"), None);
}

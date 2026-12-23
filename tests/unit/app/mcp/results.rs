use super::*;
use serde_json::json;

const RUN: &str = "0190a0a0-0000-7000-8000-000000000001";

fn route_of(ask: Ask) -> (String, Query) {
    match ask {
        Ask::Route { path, query, .. } => (path, query),
        Ask::Text(_) => panic!("a run tool asks a route"),
    }
}

#[test]
fn a_view_is_sent_as_the_routes_adjustment_and_absent_sends_nothing() {
    let (path, query) = route_of(metrics_ask(json!({"run_id": RUN, "view": "base"})).unwrap());
    assert_eq!(path, format!("/api/v1/runs/{RUN}/metrics"));
    assert_eq!(query, [("adjustment", "base".to_string())]);
    let (_, query) = route_of(slippage_ask(json!({"run_id": RUN})).unwrap());
    assert!(query.is_empty());
}

#[test]
fn the_days_need_both_dates_and_the_trades_take_every_filter() {
    assert!(daily_ask(json!({"run_id": RUN, "date_from": "2026-09-01"})).is_err());
    assert!(
        daily_ask(json!({"run_id": RUN, "date_from": "1 Sep", "date_to": "2026-09-30"})).is_err()
    );
    let (_, query) = route_of(
        trades_ask(json!({"run_id": RUN, "side": "sell", "result": "loss", "cursor": "abc"}))
            .unwrap(),
    );
    assert_eq!(
        query,
        [
            ("side", "sell".to_string()),
            ("result", "loss".to_string()),
            ("limit", "20".to_string()),
            ("cursor", "abc".to_string()),
        ]
    );
}

#[test]
fn a_trades_page_takes_at_most_80_which_fit_the_cap() {
    assert!(trades_ask(json!({"run_id": RUN, "limit": 80})).is_ok());
    assert!(trades_ask(json!({"run_id": RUN, "limit": 81})).is_err());
}

use super::*;
use axum::http::StatusCode;

const RUN: &str = "0190a0a0-0000-7000-8000-000000000001";

fn ok(body: Value) -> Answer {
    Answer {
        status: StatusCode::OK,
        body,
    }
}

fn route_of(ask: Ask) -> (Method, String, crate::mcp::tools::Query, Option<Value>) {
    match ask {
        Ask::Route {
            method,
            path,
            query,
            body,
        } => (method, path, query, body),
        Ask::Text(_) => panic!("a run tool asks a route"),
    }
}

#[test]
fn a_list_sends_the_default_limit_and_refuses_one_past_its_most() {
    let (_, path, query, _) = route_of(list_ask(json!({})).unwrap());
    assert_eq!(path, "/api/v1/runs");
    assert_eq!(
        query,
        [("order", "newest".to_string()), ("limit", "20".to_string())]
    );
    assert!(list_ask(json!({"limit": 26})).is_err());
    let refused = list_ask(json!({"strategy_id": "../admin"})).unwrap_err();
    assert_eq!(refused.code(), "bad_arguments");
}

#[test]
fn a_runs_progress_rows_are_counted_and_the_rest_stays() {
    let body = json!({"id": RUN, "job": {"status": "done", "progress": {
        "charge_rows": [1, 2, 3], "brokerage_rows": [], "lot_size_rows": [7],
        "freeze_rows": [8, 9], "days_done": 2, "metrics": {"net_pnl": {"value": 5}},
        "left_out": [{"date": "2024-05-18"}],
    }}});
    let cut = run_cut(ok(body), &json!({})).unwrap();
    let progress = &cut["job"]["progress"];
    assert_eq!(progress["charge_rows"], json!({"count": 3}));
    assert_eq!(progress["brokerage_rows"], json!({"count": 0}));
    assert_eq!(progress["lot_size_rows"], json!({"count": 1}));
    assert_eq!(progress["freeze_rows"], json!({"count": 2}));
    assert_eq!(progress["days_done"], 2);
    assert_eq!(progress["left_out"], json!({"count": 1}));
    assert!(progress.get("metrics").is_none());
    assert!(cut["left_out"].as_str().unwrap().contains("get_run_daily"));
    let without = run_cut(ok(json!({"id": RUN, "job": null})), &json!({})).unwrap();
    assert!(without["job"].is_null());
}

#[test]
fn a_comparison_takes_one_to_six_runs_and_sends_views_as_adjustments() {
    let seven: Vec<&str> = vec![RUN; 7];
    assert!(compare_ask(json!({"run_ids": seven})).is_err());
    assert!(compare_ask(json!({"run_ids": []})).is_err());
    let (method, _, _, body) =
        route_of(compare_ask(json!({"run_ids": [RUN], "views": {RUN: "base"}})).unwrap());
    assert_eq!(method, Method::POST);
    assert_eq!(
        body.unwrap(),
        json!({"run_ids": [RUN], "adjustments": {RUN: "base"}})
    );
    let wrong = compare_ask(json!({"run_ids": [RUN], "views": {RUN: "current"}})).unwrap_err();
    let message = wrong.body()["error"]["message"].to_string();
    assert!(
        message.contains("views") && message.contains("base"),
        "{message}"
    );
    let other = "0190a0a0-0000-7000-8000-000000000002";
    let stray = compare_ask(json!({"run_ids": [RUN], "views": {other: "base"}})).unwrap_err();
    assert!(stray.body().to_string().contains(other), "{stray:?}");
}

#[test]
fn a_comparison_counts_its_long_lists_and_keeps_the_metrics() {
    let body = json!({
        "runs": [{"run_id": RUN, "metrics": {"net_pnl": {"value": 5}}}],
        "dates": ["2026-09-01", "2026-09-02"], "daily": {"a": [1, 2]}, "filtered": [],
        "only_in": {"a": []}, "unknowns": [], "correlations": [[1.0]],
    });
    let cut = compare_cut(ok(body.clone()), &json!({})).unwrap();
    assert_eq!(cut["dates"], json!({"count": 2}));
    assert_eq!(cut["daily"], json!({"count": 1}));
    assert_eq!(cut["filtered"], json!({"count": 0}));
    assert_eq!(cut["only_in"], json!({"count": 1}));
    for kept in ["runs", "unknowns", "correlations"] {
        assert_eq!(cut[kept], body[kept]);
    }
}

#[test]
fn a_routes_refusal_stays_an_error() {
    let conflict = Answer {
        status: StatusCode::CONFLICT,
        body: json!({"error": {"code": "conflict", "message": "the run is not done"}}),
    };
    assert_eq!(
        run_cut(conflict, &json!({})).unwrap_err().code(),
        "conflict"
    );
}

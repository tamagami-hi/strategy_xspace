use crate::limits::support::{Ready, adjustment, ready, send};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

async fn get(ready: &Ready, query: &str) -> crate::app::Reply {
    let path = format!("/api/v1/runs/{}/breakdown?{query}", ready.run);
    let work = &ready.work;
    work.app.call(Method::GET, &path, &work.owner, None).await
}

async fn trades_of(ready: &Ready) -> Vec<Value> {
    let path = format!(
        "/api/v1/runs/{}/trades?adjustment=base&limit=500",
        ready.run
    );
    let work = &ready.work;
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    reply.body["items"].as_array().unwrap().clone()
}

#[tokio::test]
async fn a_breakdown_counts_every_trade_once_under_each_key() {
    let ready = ready().await;
    let total = trades_of(&ready).await.len();
    assert!(total > 0);
    for by in [
        "dte",
        "weekday",
        "month",
        "hour",
        "exit_reason",
        "leg",
        "vix_band",
    ] {
        let reply = get(&ready, &format!("adjustment=base&by={by}")).await;
        assert_eq!(reply.status, 200, "{by}: {}", reply.text);
        assert_eq!(reply.body["by"], by);
        let rows = reply.body["rows"].as_array().unwrap();
        let counted: u64 = rows.iter().map(|row| row["trades"].as_u64().unwrap()).sum();
        assert_eq!(counted, total as u64, "{by}");
        assert!(rows.iter().all(|row| row["key"].is_string()), "{by}");
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_breakdown_row_adds_up_to_its_trades_net() {
    let ready = ready().await;
    let trades = trades_of(&ready).await;
    let net: i128 = trades
        .iter()
        .map(|trade| {
            trade["net_pnl_nano_paise"]
                .as_str()
                .unwrap()
                .parse::<i128>()
                .unwrap()
        })
        .sum();
    let reply = get(&ready, "adjustment=base&by=month").await;
    let rows = reply.body["rows"].as_array().unwrap();
    let shown: i64 = rows
        .iter()
        .map(|row| row["net_pnl_paise"].as_i64().unwrap())
        .sum();
    let paise = (net / 1_000_000_000) as i64;
    assert!(
        (shown - paise).abs() <= rows.len() as i64,
        "{shown} against {paise}"
    );
    let row = &rows[0];
    assert!(
        row["max_profit_paise"].as_i64() >= row["max_loss_paise"].as_i64(),
        "{row}"
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_breakdown_rounds_each_figure_as_the_engine_rounds_every_net() {
    let ready = ready().await;
    let trades = trades_of(&ready).await;
    let mut months: std::collections::BTreeMap<String, Vec<i128>> = Default::default();
    for trade in &trades {
        let month = trade["entry_date"].as_str().unwrap()[..7].to_string();
        let nano: i128 = trade["net_pnl_nano_paise"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        months.entry(month).or_default().push(nano);
    }
    let paise = |nano: i128| Some(ssp_core::costs::units::pnl_paise(nano) as i64);
    let reply = get(&ready, "adjustment=base&by=month").await;
    for row in reply.body["rows"].as_array().unwrap() {
        let nets = &months[row["key"].as_str().unwrap()];
        let found = (
            row["net_pnl_paise"].as_i64(),
            row["max_profit_paise"].as_i64(),
            row["max_loss_paise"].as_i64(),
        );
        let worked = (
            paise(nets.iter().sum()),
            paise(*nets.iter().max().unwrap()),
            paise(*nets.iter().min().unwrap()),
        );
        assert_eq!(found, worked, "{row} of {nets:?}");
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_breakdown_keeps_to_its_filters_and_refuses_an_unknown_by() {
    let ready = ready().await;
    let refused = get(&ready, "by=colour").await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    let none = get(
        &ready,
        "adjustment=base&by=leg&result=win&date_from=2030-01-01",
    )
    .await;
    assert_eq!(none.body["rows"], json!([]), "{}", none.text);
    ready.work.app.stop().await;
}

async fn compare(ready: &Ready, body: Value) -> crate::app::Reply {
    let work = &ready.work;
    work.app
        .call(
            Method::POST,
            "/api/v1/runs/compare",
            &work.owner,
            Some(body),
        )
        .await
}

#[tokio::test]
async fn a_run_beside_its_adjustment_aligns_by_date_with_each_view_named() {
    let ready = ready().await;
    let work = &ready.work;
    let adjusted = send(adjustment(&ready, &work.owner, 2_000_000)).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    let view = adjusted.body["adjustment_id"].as_str().unwrap();
    let run = ready.run.to_string();
    let body = json!({"run_ids": [run], "adjustments": {run.clone(): view}});
    let reply = compare(&ready, body).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["runs"][0]["view"], view);
    let dates = reply.body["dates"].as_array().unwrap();
    let daily = reply.body["daily"][&run].as_array().unwrap();
    assert_eq!(daily.len(), dates.len());
    assert!(!dates.is_empty());
    assert_eq!(reply.body["filtered"], json!({run.clone(): []}));
    assert_eq!(reply.body["correlations"], json!([]));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn compare_takes_base_for_a_run_whose_current_view_is_an_adjustment() {
    let ready = ready().await;
    let adjusted = send(adjustment(&ready, &ready.work.owner, 2_000_000)).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    let run = ready.run.to_string();
    let viewed = |view: &str| json!({"run_ids": [run], "adjustments": {run.clone(): view}});
    let current = compare(&ready, json!({"run_ids": [run]})).await;
    assert_eq!(
        current.body["runs"][0]["view"],
        adjusted.body["adjustment_id"]
    );
    let base = compare(&ready, viewed("base")).await;
    assert_eq!(base.status, 200, "{}", base.text);
    assert_eq!(base.body["runs"][0]["view"], "base");
    let refused = compare(&ready, viewed("current")).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert!(
        refused.text.contains("base or an adjustment's id"),
        "{}",
        refused.text
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn compare_names_the_days_a_view_filters_out() {
    let ready = ready().await;
    let work = &ready.work;
    let run = ready.run.to_string();
    let base = compare(&ready, json!({"run_ids": [run]})).await;
    let dates = base.body["dates"].clone();
    let path = format!("/api/v1/runs/{run}/adjustments");
    let settings = json!({"settings": {"excluded_dates": [dates[0]]}});
    let adjusted = work
        .app
        .call(Method::POST, &path, &work.owner, Some(settings))
        .await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    let view = adjusted.body["adjustment_id"].as_str().unwrap();
    let body = json!({"run_ids": [run], "adjustments": {run.clone(): view}});
    let reply = compare(&ready, body).await;
    assert_eq!(reply.body["dates"], dates);
    assert_eq!(reply.body["filtered"][&run], json!([dates[0]]));
    assert_eq!(reply.body["daily"][&run][0], Value::Null);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn compare_refuses_too_many_runs_and_another_user_s() {
    let ready = ready().await;
    let work = &ready.work;
    let seven: Vec<Uuid> = (0..7).map(|_| Uuid::now_v7()).collect();
    assert_eq!(compare(&ready, json!({"run_ids": seven})).await.status, 400);
    assert_eq!(compare(&ready, json!({"run_ids": []})).await.status, 400);
    let body = json!({"run_ids": [ready.run]});
    let stranger = work.app.user(&work.admin, "bob").await;
    let path = "/api/v1/runs/compare";
    let refused = work
        .app
        .call(Method::POST, path, &stranger, Some(body))
        .await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    ready.work.app.stop().await;
}

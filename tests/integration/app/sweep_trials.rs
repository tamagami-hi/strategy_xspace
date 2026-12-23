use crate::limits::support::ready;
use crate::strategy::{create, edited};
use crate::sweeps::{SWEEPS, grid_body, post};
use reqwest::Method;
use serde_json::{Value, json};
use std::time::Duration as Wait;
use uuid::Uuid;

pub(crate) async fn finished(app: &crate::app::TestApp, id: &str) {
    let id: Uuid = id.parse().unwrap();
    let status = || async {
        let status: String = sqlx::query_scalar("select status from sweeps where id = $1")
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        status
    };
    tokio::time::timeout(Wait::from_secs(60), async {
        while !["done", "failed"].contains(&status().await.as_str()) {
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status().await, "done");
}

fn two_parameters(spec: &mut Value) {
    spec["parameters"]["sl_pct"] = json!({"value": 25, "sweep": {"values": [20, 25]}});
    spec["parameters"]["reentries"] = json!({"value": 1, "sweep": {"values": [0, 1, 2]}});
    spec["parameters"]["other"] = json!({"value": 5, "sweep": {"values": [5, 6]}});
}

pub(crate) async fn swept_two(work: &crate::limits::support::Work) -> (String, Value) {
    let spec = edited(two_parameters);
    let made = create(&work.app, &work.owner, "two", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let reply = post(&work.app, &work.owner, grid_body(strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap().to_string();
    finished(&work.app, &id).await;
    let path = format!("{SWEEPS}/{id}");
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    (id, read.body)
}

#[tokio::test]
async fn trials_page_in_order_and_sort_by_a_metric() {
    let ready = ready().await;
    let work = &ready.work;
    let reply = post(&work.app, &work.owner, grid_body(work.strategy)).await;
    let id = reply.body["sweep_id"].as_str().unwrap();
    finished(&work.app, id).await;
    let path = format!("{SWEEPS}/{id}/trials");
    let first = work
        .app
        .call(Method::GET, &format!("{path}?limit=4"), &work.owner, None)
        .await;
    assert_eq!(first.status, 200, "{}", first.text);
    assert_eq!(first.body["total"], 6);
    let items = first.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!(items[0]["trial_index"], 0);
    assert_eq!(items[0]["parameters"], json!({"sl_pct": 15}));
    assert!(items[0]["metrics"]["net_pnl"].is_object());
    assert!(items[0]["run_id"].is_string());
    assert_eq!(items[0]["is_oos"], Value::Null);
    assert_eq!(items[0]["window"], Value::Null);
    let cursor = first.body["next_cursor"].as_str().unwrap();
    let second = format!("{path}?limit=4&cursor={cursor}");
    let rest = work.app.call(Method::GET, &second, &work.owner, None).await;
    assert_eq!(rest.body["items"].as_array().unwrap().len(), 2);
    assert_eq!(rest.body["next_cursor"], Value::Null);
    let sorted = format!("{path}?sort=net_pnl&order=desc&limit=6");
    let best = work.app.call(Method::GET, &sorted, &work.owner, None).await;
    let nets: Vec<i64> = best.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["metrics"]["net_pnl"]["value"].as_i64().unwrap())
        .collect();
    assert!(nets.windows(2).all(|pair| pair[0] >= pair[1]), "{nets:?}");
    let refused = work
        .app
        .call(Method::GET, &format!("{path}?sort=luck"), &work.owner, None)
        .await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_surface_holds_the_other_parameters_at_the_best_trials_and_names_them() {
    let ready = ready().await;
    let work = &ready.work;
    let (id, sweep) = swept_two(work).await;
    let path = format!("{SWEEPS}/{id}/surface?x=sl_pct&y=reentries&metric=net_pnl");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(
        reply.body["x"],
        json!({"name": "sl_pct", "values": [20, 25]})
    );
    assert_eq!(
        reply.body["y"],
        json!({"name": "reentries", "values": [0, 1, 2]})
    );
    assert_eq!(reply.body["metric"], "net_pnl");
    assert_eq!(reply.body["unit"], "paise");
    let best = &sweep["best_trial"]["parameters"];
    assert_eq!(reply.body["fixed"], json!({"other": best["other"]}));
    let z = reply.body["z"].as_array().unwrap();
    assert_eq!(z.len(), 3);
    assert!(z.iter().all(|row| row.as_array().unwrap().len() == 2));
    assert!(
        z.iter()
            .flat_map(|row| row.as_array().unwrap())
            .all(Value::is_number)
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_surface_over_an_axis_the_sweep_did_not_vary_is_refused() {
    let ready = ready().await;
    let work = &ready.work;
    let (id, _) = swept_two(work).await;
    for query in [
        "x=nope&y=reentries&metric=net_pnl",
        "x=sl_pct&y=sl_pct&metric=net_pnl",
        "x=sl_pct&y=reentries&metric=luck",
    ] {
        let path = format!("{SWEEPS}/{id}/surface?{query}");
        let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
        assert_eq!(reply.status, 400, "{query}: {}", reply.text);
    }
    let bob = work.app.user(&work.admin, "bob").await;
    let path = format!("{SWEEPS}/{id}/trials");
    assert_eq!(
        work.app.call(Method::GET, &path, &bob, None).await.status,
        404
    );
    ready.work.app.stop().await;
}

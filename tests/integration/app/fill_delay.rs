use crate::runs::{RUNS, post_run, run_body, started, strategy_of};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

fn asked(strategy: Uuid, model: &str, delay: Value) -> Value {
    let mut body = run_body(strategy, "2026-09-01", "2026-09-01");
    body["fill_model"] = json!(model);
    if !delay.is_null() {
        body["fill_delay_seconds"] = delay;
    }
    body
}

#[tokio::test]
async fn a_run_keeps_its_fill_delay_beside_the_model_the_previous_release_knows() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "delayed", "NIFTY").await;
    for (model, delay, stored, shown) in [
        ("next_touch", json!(2), ("next_touch", Some(2)), 2),
        ("next_touch", json!(5), ("next_touch", Some(5)), 5),
        ("next_touch", json!(0), ("same_touch", Some(0)), 0),
        ("same_touch", json!(1), ("next_touch", Some(1)), 1),
        ("next_touch", Value::Null, ("next_touch", Some(1)), 1),
        ("same_touch", Value::Null, ("same_touch", Some(0)), 0),
        ("ltp", Value::Null, ("ltp", None), 0),
        ("ltp", json!(0), ("ltp", None), 0),
    ] {
        let reply = post_run(&app, &admin, asked(strategy, model, delay.clone())).await;
        assert_eq!(reply.status, 202, "{model} {delay}: {}", reply.text);
        let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
        let row: (String, Option<i32>) =
            sqlx::query_as("select fill_model, fill_delay_seconds from runs where id = $1")
                .bind(run)
                .fetch_one(&app.pool)
                .await
                .unwrap();
        assert_eq!((row.0.as_str(), row.1), stored, "{model} {delay}");
        let read = app
            .call(Method::GET, &format!("{RUNS}/{run}"), &admin, None)
            .await;
        assert_eq!(read.body["fill_model"], json!(stored.0), "{}", read.text);
        assert_eq!(
            read.body["fill_delay_seconds"],
            json!(shown),
            "{}",
            read.text
        );
    }
    app.stop().await;
}

#[tokio::test]
async fn a_run_stored_without_a_delay_reads_as_its_model_s_own() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "older", "NIFTY").await;
    for (model, own) in [("next_touch", 1), ("same_touch", 0), ("ltp", 0)] {
        let reply = post_run(&app, &admin, asked(strategy, model, Value::Null)).await;
        let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
        sqlx::query("update runs set fill_delay_seconds = null where id = $1")
            .bind(run)
            .execute(&app.pool)
            .await
            .unwrap();
        let read = app
            .call(Method::GET, &format!("{RUNS}/{run}"), &admin, None)
            .await;
        assert_eq!(read.body["fill_delay_seconds"], json!(own), "{model}");
    }
    app.stop().await;
}

#[tokio::test]
async fn a_delay_that_is_not_whole_seconds_from_zero_or_is_beside_ltp_is_refused() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "refused", "NIFTY").await;
    for (model, delay) in [
        ("next_touch", json!(-1)),
        ("next_touch", json!(4_294_967_296_i64)),
        ("ltp", json!(3)),
    ] {
        let reply = post_run(&app, &admin, asked(strategy, model, delay.clone())).await;
        assert_eq!(reply.status, 400, "{model} {delay}: {}", reply.text);
        assert_eq!(reply.body["error"]["code"], json!("validation_failed"));
        let details = reply.body["error"]["details"].as_array().unwrap();
        assert_eq!(
            details[0]["path"],
            json!("fill_delay_seconds"),
            "{}",
            reply.text
        );
    }
    let fractional = post_run(&app, &admin, asked(strategy, "next_touch", json!(1.5))).await;
    assert!(fractional.status >= 400, "{}", fractional.text);
    let made: i64 = sqlx::query_scalar("select count(*) from runs")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(made, 0);
    app.stop().await;
}

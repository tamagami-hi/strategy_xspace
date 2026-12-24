use super::attached::post as replayed;
use super::stock_strategy::{DAY, STOCK, Stocked, attached, equity_of, stocked, strategy};
use crate::app::Reply;
use crate::runs::{builder_jobs, post_run, run_body};
use crate::sweeps::grid_body;
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

async fn called(stocked: &Stocked, method: Method, path: &str, body: Option<Value>) -> Reply {
    let (app, owner) = (&stocked.app, &stocked.owner);
    app.call(method, path, owner, body).await
}

async fn stored(stocked: &Stocked, id: Uuid, spec: &Value) {
    sqlx::query(
        "insert into strategy_versions \
         (strategy_id, version, owner_id, created_by, spec, schema_version) \
         select strategy_id, 2, owner_id, created_by, $2, schema_version \
         from strategy_versions where strategy_id = $1 and version = 1",
    )
    .bind(id)
    .bind(spec)
    .execute(&stocked.app.pool)
    .await
    .unwrap();
}

async fn locked(stocked: &Stocked, id: Uuid) -> String {
    let path = format!("/api/v1/strategies/{id}/holdout");
    let body = json!({ "from_date": DAY, "to_date": DAY });
    let lock = called(stocked, Method::POST, &path, Some(body)).await;
    assert_eq!(lock.status, 201, "{}", lock.text);
    lock.body["holdout_id"].as_str().unwrap().to_string()
}

fn names(reply: &Reply, (code, path, message): (&str, &str, &str), route: &str) {
    let status = if route.starts_with("the builder") {
        400
    } else {
        422
    };
    assert_eq!(reply.status, status, "{route}: {}", reply.text);
    let detail = &reply.body["error"]["details"][0];
    let told = [&detail["problem"], &detail["path"], &detail["message"]];
    assert_eq!(told, [code, path, message], "{route}: {}", reply.text);
}

async fn refused_on_every_route(stocked: &Stocked, id: Uuid, issue: (&str, &str, &str)) {
    let second = |mut body: Value| {
        body["strategy_version"] = json!(2);
        body
    };
    let run = second(run_body(id, DAY, DAY));
    names(
        &post_run(&stocked.app, &stocked.owner, run).await,
        issue,
        "run",
    );
    let sweep = second(grid_body(id));
    let mut walked = sweep.clone();
    walked["split"] = json!({
        "in_sample_days": 1, "out_of_sample_days": 1, "anchored": false, "step_days": 1,
    });
    for (path, body) in [
        ("/api/v1/sweeps", sweep),
        ("/api/v1/sweeps/walk-forward", walked),
    ] {
        names(
            &called(stocked, Method::POST, path, Some(body)).await,
            issue,
            path,
        );
    }
    let holdout = locked(stocked, id).await;
    let spend = json!({
        "strategy_version": 2, "name": "the last look", "data_mode": "per_second",
        "bar_timeframe": null, "fill_model": "next_touch", "capital_paise": 50_000_000,
        "brokerage_plan_id": null, "include_untrusted_days": false,
    });
    let path = format!("/api/v1/holdouts/{holdout}/spend");
    names(
        &called(stocked, Method::POST, &path, Some(spend)).await,
        issue,
        "hold-out",
    );
    assert_eq!(builder_jobs(&stocked.app).await, 0);
}

async fn refused_in_a_replay(stocked: &Stocked, id: Uuid, issue: (&str, &str, &str)) {
    let mut body = attached(id, STOCK);
    body["strategy"]["strategy_version"] = json!(2);
    let reply = replayed(&stocked.app, &stocked.owner, body).await;
    names(&reply, issue, "replay");
}

#[tokio::test]
async fn a_stock_s_shares_that_read_a_straddle_are_refused_on_every_route_and_still_open() {
    let stocked = stocked().await;
    let message = "it reads an option chain (an option, a straddle, their IV or a put-call ratio), which a stock strategy (M&M) with no option leg does not open";
    let issue = ("E_STOCK_OPTION", "/exit_conditions/0/expr", message);
    let mut spec = equity_of(STOCK);
    spec["exit_conditions"] = json!([{ "exit": "all", "expr": "straddle(\"atm\") > 0" }]);
    let body = json!({ "spec": spec });
    let check = called(
        &stocked,
        Method::POST,
        "/api/v1/strategies/validate",
        Some(body),
    )
    .await;
    names(&check, issue, "the builder's check");
    let body = json!({ "name": "the M&M straddle reader", "spec": spec });
    let saved = called(&stocked, Method::POST, "/api/v1/strategies", Some(body)).await;
    names(&saved, issue, "the builder's save");

    let id = strategy(&stocked, "the M&M shares", equity_of(STOCK)).await;
    stored(&stocked, id, &spec).await;
    refused_in_a_replay(&stocked, id, issue).await;
    refused_on_every_route(&stocked, id, issue).await;
    let path = format!("/api/v1/strategies/{id}/versions/2");
    let opened = called(&stocked, Method::GET, &path, None).await;
    assert_eq!(opened.status, 200, "{}", opened.text);
    assert_eq!(opened.body["spec"], spec);
    stocked.app.stop().await;
}

#[tokio::test]
async fn a_stock_s_regime_filter_is_refused_on_every_route_that_runs_it_per_second() {
    let stocked = stocked().await;
    let message =
        "regimes read the archive's daily table, which holds an index's days and no stock's";
    let issue = ("E_SERIES_FOR_MODE", "/filters/regimes", message);
    let mut spec = equity_of(STOCK);
    spec["filters"]["regimes"] = json!({ "trend": ["up"] });
    let id = strategy(&stocked, "the M&M trend", spec.clone()).await;
    stored(&stocked, id, &spec).await;
    refused_in_a_replay(&stocked, id, issue).await;
    refused_on_every_route(&stocked, id, issue).await;
    stocked.app.stop().await;
}

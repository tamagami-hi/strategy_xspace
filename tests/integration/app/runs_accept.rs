use crate::app::{Reply, TestApp};
use crate::runs::{post_run, run_body};
use crate::store_jobs::settled;
use crate::strategy::{create, edited};
use serde_json::{Value, json};
use ssp_app::jobs::builder::accepted_of;
use ssp_core::backtest::Accepted;
use std::path::Path;
use uuid::Uuid;

const WARNING: &str = "W_DTE_NO_EXPIRY";

async fn app() -> TestApp {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/matrix-runs/regular");
    TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await
}

fn equity_only(dte: Value) -> Value {
    edited(|spec| {
        spec["underlying"] = json!({"type": "stock", "symbol": "M&M"});
        spec["legs"].as_array_mut().unwrap().truncate(1);
        spec["legs"][0]["instrument"] = json!({"type": "equity"});
        spec["legs"][0]["strike"] = Value::Null;
        spec["legs"][0]["risk"]["stop_loss"] = Value::Null;
        spec["legs"][0]["risk"]["target"] = Value::Null;
        spec["legs"][0]["reentry"] = Value::Null;
        spec["overall_risk"] = Value::Null;
        spec["filters"]["dte"] = dte;
    })
}

async fn run_of(app: &TestApp, spec: Value, accepted: Option<Value>) -> Reply {
    let admin = app.admin().await;
    settled(app).await;
    let created = create(app, &admin, "equity", spec).await;
    assert_eq!(created.status, 201, "{}", created.text);
    let id: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    let mut body = run_body(id, "2026-10-29", "2026-10-30");
    if let Some(accepted) = accepted {
        body["accepted_warnings"] = accepted;
    }
    post_run(app, &admin, body).await
}

#[tokio::test]
async fn a_dte_filter_on_an_equity_only_strategy_asks_the_caller_first() {
    let app = app().await;
    let refused = run_of(&app, equity_only(json!([0, 1])), None).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "validation_failed");
    let detail = &refused.body["error"]["details"][0];
    assert_eq!(detail["problem"], WARNING, "{}", refused.text);
    assert_eq!(detail["path"], "/filters/dte");
    let jobs: i64 = sqlx::query_scalar("select count(*) from jobs where kind = 'builder_run'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(jobs, 0);
    app.stop().await;
}

#[tokio::test]
async fn an_accepted_warning_passes_the_check_and_is_carried_to_the_job() {
    let app = app().await;
    let accepted = json!([WARNING]);
    let reply = run_of(&app, equity_only(json!([0, 1])), Some(accepted)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let target: Value = sqlx::query_scalar("select target from jobs where kind = 'builder_run'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let accepted = Accepted {
        dte_filter_not_applied: true,
    };
    assert_eq!(accepted_of(&target), accepted);
    app.stop().await;
}

#[tokio::test]
async fn a_warning_nobody_named_is_refused() {
    let app = app().await;
    let accepted = json!(["W_SOMETHING_ELSE"]);
    let refused = run_of(&app, equity_only(json!([0, 1])), Some(accepted)).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert_eq!(
        refused.body["error"]["details"][0]["path"],
        "accepted_warnings"
    );
    app.stop().await;
}

#[test]
fn the_job_s_target_carries_the_acceptance_and_its_absence() {
    let run = Uuid::nil();
    assert_eq!(accepted_of(&json!({"run_id": run})), Accepted::default());
    let target = json!({"run_id": run, "dte_filter_not_applied": true});
    let accepted = Accepted {
        dte_filter_not_applied: true,
    };
    assert_eq!(accepted_of(&target), accepted);
}

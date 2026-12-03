use crate::app::{Auth, Reply, TestApp};
use crate::builder::{ended, examples, queued, start};
use crate::isolation::caller_of;
use crate::runs::{RUNS, post_run, run_body};
use crate::strategy::{create, example_a};
use reqwest::Method;
use serde_json::{Map, Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW, RUN_FILE, RunRecord};
use ssp_core::metrics::report::METRICS_FILE;
use ssp_core::results::json::read_json;
use ssp_core::results::view::{VIEW_DIR, VIEW_FILE};
use std::path::PathBuf;
use uuid::Uuid;

struct Finished {
    app: TestApp,
    ann: Auth,
    run: Uuid,
    folder: PathBuf,
}

async fn finished() -> Finished {
    let app = start(crate::app::START, &examples()).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let (_, run) = queued(&app, &ann).await;
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let owner = caller_of(&app, "ann").await.id;
    let folder = run_folder(app.data_path(), owner, run);
    Finished {
        app,
        ann,
        run,
        folder,
    }
}

async fn apply(done: &Finished, settings: Value) -> Reply {
    let path = format!("{RUNS}/{}/adjustments", done.run);
    let body = json!({ "settings": settings });
    done.app
        .call(Method::POST, &path, &done.ann, Some(body))
        .await
}

const GATE_KEYS: [&str; 18] = [
    "gross_pnl",
    "slippage_measured",
    "slippage_pct",
    "charges",
    "net_pnl",
    "trades",
    "days_total",
    "days_traded",
    "pi",
    "win_rate",
    "avg_win",
    "avg_loss",
    "best_day",
    "worst_day",
    "max_drawdown",
    "max_drawdown_trading_days",
    "max_drawdown_calendar_days",
    "labels",
];

fn rewrite(path: PathBuf, change: impl FnOnce(&mut Map<String, Value>)) {
    let mut stored: Map<String, Value> =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    change(&mut stored);
    std::fs::write(path, serde_json::to_vec(&stored).unwrap()).unwrap();
}

fn rewrite_metrics(done: &Finished, change: impl FnOnce(&mut Map<String, Value>)) {
    rewrite(done.folder.join(METRICS_FILE), change);
}

async fn base_metrics(done: &Finished) -> Reply {
    let path = format!("{RUNS}/{}/metrics?adjustment=base", done.run);
    done.app.call(Method::GET, &path, &done.ann, None).await
}

#[tokio::test]
async fn a_metrics_file_from_the_stage_a_gate_serves_its_keys_by_position_and_takes_an_adjustment()
{
    let done = finished().await;
    rewrite_metrics(&done, |stored| {
        stored.retain(|key, _| key == "ssp_schema" || GATE_KEYS.contains(&key.as_str()));
    });
    let reply = base_metrics(&done).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let served = reply.body["metrics"].as_object().unwrap();
    let mut keys: Vec<&str> = served.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let mut gate = GATE_KEYS.to_vec();
    gate.extend(["legs", "trades_counted"]);
    gate.sort_unstable();
    assert_eq!(keys, gate);
    assert_eq!(served["trades_counted"], "positions");
    let adjusted = apply(&done, json!({"weekdays": ["wed"]})).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    done.app.stop().await;
}

#[tokio::test]
async fn a_metrics_file_with_no_labels_at_all_still_takes_an_adjustment() {
    let done = finished().await;
    rewrite_metrics(&done, |stored| {
        stored.remove("labels");
    });
    let adjusted = apply(&done, json!({"weekdays": ["wed"]})).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    done.app.stop().await;
}

#[tokio::test]
async fn a_metrics_file_from_a_later_release_is_read_past_what_this_build_does_not_know() {
    let done = finished().await;
    rewrite_metrics(&done, |stored| {
        stored.insert(
            "a_later_metric".to_string(),
            json!({"value": 1, "n": 1, "unit": "a_later_unit"}),
        );
        stored["net_pnl"]["a_later_detail"] = json!(true);
    });
    let reply = base_metrics(&done).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert!(reply.body["metrics"]["net_pnl"]["value"].is_number());
    let adjusted = apply(&done, json!({"weekdays": ["wed"]})).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    done.app.stop().await;
}

#[tokio::test]
async fn a_run_kept_before_the_benchmark_is_served_as_kept_and_its_adjustment_needs_one() {
    let done = finished().await;
    rewrite_metrics(&done, |stored| {
        stored.remove("psr_benchmark");
    });
    let reply = base_metrics(&done).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["metrics"].get("psr_benchmark"), None);
    let adjusted = apply(&done, json!({"weekdays": ["wed"]})).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    let needing = &adjusted.body["metrics"]["psr_benchmark"];
    assert_eq!(needing["needs"], "benchmark");
    assert_eq!(needing["value"], Value::Null);
    done.app.stop().await;
}

#[tokio::test]
async fn a_benchmark_reaches_run_json_and_every_view_and_the_run_is_one_trial() {
    let app = start(crate::app::START, &examples()).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let created = create(&app, &ann, "example A", example_a()).await;
    assert_eq!(created.status, 201, "{}", created.text);
    let strategy: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    let mut body = run_body(strategy, "2026-10-26", "2026-10-28");
    body["benchmark_sharpe"] = json!(1.5);
    let reply = post_run(&app, &ann, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let owner = caller_of(&app, "ann").await.id;
    let folder = run_folder(app.data_path(), owner, run);
    let done = Finished {
        app,
        ann,
        run,
        folder,
    };
    let record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    assert_eq!(record.benchmark_sharpe, Some(1.5));
    let served = base_metrics(&done).await;
    assert_eq!(served.body["metrics"]["psr_benchmark"].get("needs"), None);
    let trials: i64 = sqlx::query_scalar("select count(*) from trial_ledger where run_id = $1")
        .bind(run)
        .fetch_one(&done.app.pool)
        .await
        .unwrap();
    assert_eq!(trials, 1);
    let adjusted = apply(&done, json!({"weekdays": ["mon", "tue", "wed"]})).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    assert_eq!(adjusted.body["metrics"]["psr_benchmark"].get("needs"), None);
    done.app.stop().await;
}

#[tokio::test]
async fn a_run_and_a_view_file_from_a_later_release_still_take_an_adjustment() {
    let done = finished().await;
    rewrite(done.folder.join(RUN_FILE), |stored| {
        stored.insert("a_later_field".to_string(), json!(1));
        stored["rows"]["a_later_rows"] = json!([1]);
    });
    let view = done.folder.join(ANALYSIS_DIR).join(BASE_VIEW);
    rewrite(view.join(VIEW_DIR).join(VIEW_FILE), |stored| {
        stored.insert("a_later_field".to_string(), json!(1));
        stored["settings"]["a_later_filter"] = json!(true);
    });
    let adjusted = apply(&done, json!({"weekdays": ["wed"]})).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    done.app.stop().await;
}

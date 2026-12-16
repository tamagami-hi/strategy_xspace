use crate::app::{Auth, Reply, TestApp};
use crate::isolation::caller_of;
use crate::runs::{RUNS, post_run, run_body};
use crate::strategy::{create, edited, example_a};
use aws_lc_rs::digest::{SHA256, digest};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::db::tables;
use ssp_app::jobs::builder::run_folder;
use ssp_app::jobs::charged::run_kind;
use ssp_core::adjust::view::{Run, Stored, adjust};
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::costs::charges::Tables;
use ssp_core::exchange::Exchange;
use ssp_core::metrics::positions::Books;
use ssp_core::metrics::report::{METRICS_FILE, Metrics, OPTIMISTIC_FILLS, UNVERIFIED_RATES};
use ssp_core::results::daily::{DAILY_FILE, DailyRow};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::read_json;
use ssp_core::results::path::{PATH_FILE, Stretch};
use ssp_core::results::settings::{DayOfWeek, Settings};
use ssp_core::results::table::read_table;
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::tables::{ChargeRow, InstrumentKind};
use std::path::{Path, PathBuf};
use std::time::Duration as Wait;
use uuid::Uuid;

pub struct Finished {
    pub app: TestApp,
    admin: Auth,
    pub ann: Auth,
    pub run: Uuid,
    pub folder: PathBuf,
}

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples")
}

pub async fn finished() -> Finished {
    finished_with("next_touch").await
}

async fn finished_with(fill_model: &str) -> Finished {
    let archive = examples();
    let root = archive.to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let created = create(&app, &ann, "example A", example_a()).await;
    let strategy: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    let mut body = run_body(strategy, "2026-10-26", "2026-10-28");
    body["fill_model"] = json!(fill_model);
    let reply = post_run(&app, &ann, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    let deadline = tokio::time::Instant::now() + Wait::from_secs(30);
    loop {
        let status: String = sqlx::query_scalar("select status from runs where id = $1")
            .bind(run)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        if status == "done" {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the run is {status}"
        );
        tokio::time::sleep(Wait::from_millis(50)).await;
    }
    let ann_id = caller_of(&app, "ann").await.id;
    let folder = run_folder(app.data_path(), ann_id, run);
    Finished {
        app,
        admin,
        ann,
        run,
        folder,
    }
}

pub async fn apply(done: &Finished, auth: &Auth, settings: Value) -> Reply {
    let path = format!("{RUNS}/{}/adjustments", done.run);
    let body = json!({ "settings": settings });
    done.app.call(Method::POST, &path, auth, Some(body)).await
}

async fn count(app: &TestApp, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&app.pool).await.unwrap()
}

async fn expected(done: &Finished, settings: &Settings) -> Value {
    let record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    let charges: Vec<_> = tables::charges(&done.app.pool)
        .await
        .unwrap()
        .into_iter()
        .filter(|row| record.rows.charges.contains(&row.id))
        .collect();
    let exchange = Exchange::from_name(&record.exchange).unwrap();
    expected_on(done, settings, exchange, &charges)
}

pub fn expected_on(
    done: &Finished,
    settings: &Settings,
    exchange: Exchange,
    charges: &[ChargeRow],
) -> Value {
    let record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    let base: Metrics = read_json(&done.folder.join(METRICS_FILE)).unwrap();
    let fills: Vec<Fill> = read_table(&done.folder.join(FILLS_FILE)).unwrap();
    let trades: Vec<Trade> = read_table(&done.folder.join(TRADES_FILE)).unwrap();
    let days: Vec<DailyRow> = read_table(&done.folder.join(DAILY_FILE)).unwrap();
    let path: Vec<Stretch> = read_table(&done.folder.join(PATH_FILE)).unwrap();
    let run = Run {
        exchange,
        kind: InstrumentKind::IndexOption,
        tables: Tables {
            charges,
            plan: None,
        },
        unverified_rates: base.labels.iter().any(|label| label == UNVERIFIED_RATES),
        capital_paise: record.capital_paise,
        benchmark_sharpe: None,
        risk_free_rates: Vec::new(),
        strategy: record.strategy.clone(),
        intraday: true,
        books: Books::one(),
        special_days: Default::default(),
        floors: ssp_core::results::floors::SaleFloors::default(),
        session_dte: None,
    };
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
        path: &path,
    };
    serde_json::to_value(adjust(&stored, settings, &run).metrics).unwrap()
}

fn seed_of(text: &str) -> String {
    let hashed = digest(&SHA256, text.as_bytes());
    u64::from_be_bytes(hashed.as_ref()[..8].try_into().unwrap()).to_string()
}

#[tokio::test]
async fn a_run_with_no_stored_path_leaves_its_adjustment_s_intraday_drawdown_unknown() {
    let done = finished().await;
    std::fs::remove_file(done.folder.join(PATH_FILE)).unwrap();
    let reply = apply(&done, &done.ann, json!({"weekdays": ["wed"]})).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let found = &reply.body["metrics"]["intraday_max_drawdown"];
    assert_eq!(found["value"], Value::Null);
    assert_eq!(found["n"], 0);
    done.app.stop().await;
}

#[tokio::test]
async fn an_adjustment_is_computed_in_the_request_and_records_one_trial() {
    let done = finished().await;
    let asked = json!({"weekdays": ["wed"], "slippage_pct": "1.0", "dte": [6, 0, 6]});
    let first = apply(&done, &done.ann, asked).await;
    assert_eq!(first.status, 201, "{}", first.text);
    assert_eq!(first.body["trial_recorded"], true);
    let id: Uuid = first.body["adjustment_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let settings = Settings {
        slippage_pct_ppb: Some(10_000_000),
        dte: Some(vec![0, 6]),
        weekdays: Some(vec![DayOfWeek::Wed]),
        ..Settings::default()
    };
    assert_eq!(
        first.body["settings"],
        serde_json::to_value(&settings).unwrap()
    );
    let mut want = expected(&done, &settings).await;
    want["family_trials"] = json!(2);
    assert_eq!(first.body["metrics"], want);
    let kept = first.body["metrics"]["trades"]["value"].as_i64().unwrap();
    assert!(kept > 0, "the adjustment kept no trade");
    let ledger = "select count(*) from trial_ledger";
    assert_eq!(count(&done.app, ledger).await, 2);
    let view = done.folder.join(format!("analysis/{id}/view"));
    assert!(view.join("daily.parquet").is_file() && view.join("view.json").is_file());
    let analysis: (Uuid, String, String) = sqlx::query_as(
        "select id, seed::text, output_path from analyses where adjustment_id = $1 \
             and kind = 'full'",
    )
    .bind(id)
    .fetch_one(&done.app.pool)
    .await
    .unwrap();
    assert_eq!(first.body["analysis_id"], json!(analysis.0));
    assert_eq!(analysis.1, seed_of(&format!("{}/{id}/full", done.run)));
    let current: Option<Uuid> =
        sqlx::query_scalar("select current_adjustment_id from runs where id = $1")
            .bind(done.run)
            .fetch_one(&done.app.pool)
            .await
            .unwrap();
    assert_eq!(current, Some(id));
    let daily = format!("{RUNS}/{}/daily", done.run);
    let days = done.app.call(Method::GET, &daily, &done.ann, None).await;
    assert_eq!(days.body["view"], json!(id));
    let again = json!({"dte": [0, 6], "slippage_pct_ppb": 10_000_000, "weekdays": ["wed"]});
    let repeated = apply(&done, &done.ann, again).await;
    assert_eq!(repeated.status, 200, "{}", repeated.text);
    assert_eq!(
        (
            &repeated.body["adjustment_id"],
            &repeated.body["trial_recorded"]
        ),
        (&json!(id), &json!(false))
    );
    assert_eq!(repeated.body["metrics"], want);
    assert_eq!(count(&done.app, ledger).await, 2);
    let analyses = "select count(*) from analyses where kind = 'full'";
    assert_eq!(count(&done.app, analyses).await, 2);
    let other = apply(&done, &done.ann, json!({"slippage_pct": "0.25"})).await;
    assert_eq!(other.status, 201, "{}", other.text);
    assert_eq!(other.body["metrics"]["family_trials"], 3);
    let listed = done
        .app
        .call(
            Method::GET,
            &format!("{RUNS}/{}/adjustments", done.run),
            &done.ann,
            None,
        )
        .await;
    assert_eq!(
        listed.body["current_adjustment_id"],
        other.body["adjustment_id"]
    );
    let items = listed.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{}", listed.text);
    assert_eq!(
        (
            &items[0]["adjustment_id"],
            &items[0]["created_by"],
            &items[0]["analysis_status"]
        ),
        (&json!(id), &json!("ann"), &json!("queued"))
    );
    assert_eq!(items[0]["metrics"], expected(&done, &settings).await);
    let back = apply(
        &done,
        &done.ann,
        json!({"slippage_pct": "1", "weekdays": ["wed"], "dte": [0, 6]}),
    )
    .await;
    assert_eq!(
        (back.status, &back.body["adjustment_id"]),
        (200, &json!(id))
    );
    let listed = done
        .app
        .call(
            Method::GET,
            &format!("{RUNS}/{}/adjustments", done.run),
            &done.ann,
            None,
        )
        .await;
    assert_eq!(listed.body["current_adjustment_id"], json!(id));
    done.app.stop().await;
}

#[tokio::test]
async fn only_the_owner_applies_and_a_bad_setting_is_refused_naming_it() {
    let done = finished().await;
    let bob = done.app.user(&done.admin, "bob").await;
    let cat = done.app.user(&done.admin, "cat").await;
    let shares = format!("{RUNS}/{}/shares", done.run);
    let share = json!({"grantee_username": "cat"});
    let shared = done
        .app
        .call(Method::POST, &shares, &done.ann, Some(share))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    for auth in [&bob, &cat, &done.admin] {
        let refused = apply(&done, auth, json!({"slippage_pct": "1"})).await;
        assert_eq!(refused.status, 404, "{}", refused.text);
    }
    let listing = format!("{RUNS}/{}/adjustments", done.run);
    for auth in [&cat, &done.admin] {
        let listed = done.app.call(Method::GET, &listing, auth, None).await;
        assert_eq!(listed.status, 200, "{}", listed.text);
    }
    assert_eq!(
        done.app
            .call(Method::GET, &listing, &bob, None)
            .await
            .status,
        404
    );
    for (settings, path) in [
        (json!({"slippage_pct": "1.12345678"}), "slippage_pct"),
        (json!({"slippage_pct": 1.5}), "slippage_pct"),
        (
            json!({"slippage_pct": "1", "slippage_pct_ppb": 1}),
            "slippage_pct",
        ),
        (json!({"slippage_pct_ppb": -1}), "slippage_pct_ppb"),
        (json!({"weekdays": ["funday"]}), "settings"),
        (json!({"luck": true}), "settings"),
        (json!([1, 2]), "settings"),
    ] {
        let refused = apply(&done, &done.ann, settings.clone()).await;
        assert_eq!(refused.status, 400, "{settings}: {}", refused.text);
        assert_eq!(
            refused.body["error"]["details"][0]["path"], path,
            "{settings}"
        );
    }
    assert_eq!(
        count(&done.app, "select count(*) from run_adjustments").await,
        0
    );
    sqlx::query("update runs set status = 'running' where id = $1")
        .bind(done.run)
        .execute(&done.app.pool)
        .await
        .unwrap();
    let waiting = apply(&done, &done.ann, json!({"slippage_pct": "1"})).await;
    assert_eq!(waiting.status, 409, "{}", waiting.text);
    done.app.stop().await;
}

fn labels(metrics: &Value) -> Vec<&str> {
    let labels = metrics["labels"].as_array().unwrap();
    labels.iter().map(|label| label.as_str().unwrap()).collect()
}

#[tokio::test]
async fn an_optimistic_fill_model_runs_and_its_label_stays_on_each_adjustment() {
    for fill_model in ["same_touch", "ltp"] {
        let done = finished_with(fill_model).await;
        let base: Metrics = read_json(&done.folder.join(METRICS_FILE)).unwrap();
        assert!(base.labels.iter().any(|label| label == OPTIMISTIC_FILLS));
        let settings = json!({"slippage_pct_ppb": 1_000});
        let first = apply(&done, &done.ann, settings.clone()).await;
        assert_eq!(first.status, 201, "{}", first.text);
        assert!(
            labels(&first.body["metrics"]).contains(&OPTIMISTIC_FILLS),
            "{fill_model}"
        );
        let again = apply(&done, &done.ann, settings).await;
        assert_eq!(again.status, 200, "{}", again.text);
        assert!(labels(&again.body["metrics"]).contains(&OPTIMISTIC_FILLS));
        done.app.stop().await;
    }
}

#[tokio::test]
async fn an_adjustment_of_a_next_touch_run_is_not_labelled_optimistic() {
    let done = finished().await;
    let reply = apply(&done, &done.ann, json!({"slippage_pct_ppb": 1_000})).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    assert!(!labels(&reply.body["metrics"]).contains(&OPTIMISTIC_FILLS));
    done.app.stop().await;
}

#[test]
fn an_adjustment_charges_the_kind_the_run_s_legs_trade() {
    let future = edited(|spec| {
        spec["legs"].as_array_mut().unwrap().truncate(1);
        spec["legs"][0]["instrument"] = json!({"type": "future", "slot": "current"});
        spec["legs"][0]["strike"] = Value::Null;
    });
    assert_eq!(run_kind(&example_a()), Ok(InstrumentKind::IndexOption));
    assert_eq!(run_kind(&future), Ok(InstrumentKind::IndexFuture));
    let stock = edited(|spec| {
        spec["legs"].as_array_mut().unwrap().truncate(1);
        spec["legs"][0]["instrument"] = json!({"type": "future", "slot": "current"});
        spec["legs"][0]["strike"] = Value::Null;
        spec["underlying"] = json!({"type": "stock", "symbol": "RELIANCE"});
    });
    assert_eq!(run_kind(&stock), Ok(InstrumentKind::StockFuture));
    assert!(run_kind(&json!({"not": "a document"})).is_err());
}

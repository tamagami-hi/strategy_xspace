use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_hybrid::{first_body, sources, walked};
use crate::runs_ohlc::{candle_app, candle_week, colour, strategy_of};
use crate::runs_ohlc_sweeps::{bytes_of, posted, same_trades, swept, trial_at};
use crate::sweeps::{SWEEPS, grid_body};
use crate::walk_forward;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::RUN_FILE;
use ssp_core::results::daily::DataSource;
use time::macros::date;
use uuid::Uuid;

fn hybrid_sweep(mut body: Value, first: &str) -> Value {
    let run = first_body(Uuid::nil(), colour(), first);
    for field in [
        "date_from",
        "date_to",
        "data_mode",
        "bar_timeframe",
        "fill_model",
        "candles",
    ] {
        body[field] = run[field].clone();
    }
    body
}

async fn hybrid_run(app: &TestApp, auth: &Auth, strategy: Uuid, first: &str) -> Uuid {
    let reply = post_run(app, auth, first_body(strategy, colour(), first)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    run
}

async fn stored_candles(app: &TestApp, sweep: Uuid) -> Vec<Option<Value>> {
    sqlx::query_scalar("select candles from runs where sweep_id = $1 order by trial_index")
        .bind(sweep)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_hybrid_sweeps_trial_writes_byte_for_byte_the_hybrid_run_of_its_value() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let owner = caller_of(&app, "ann").await.id;
    let strategy = strategy_of(&app, &ann, swept()).await;
    let alone = hybrid_run(&app, &ann, strategy, "minutes").await;
    let body = hybrid_sweep(grid_body(strategy), "minutes");
    let sweep = posted(&app, &ann, SWEEPS, body).await;
    let stored = json!({ "path": "colour", "slippage_paise": 50, "iv": null, "prefer": "minutes" });
    assert_eq!(stored_candles(&app, sweep).await, vec![Some(stored); 3]);
    let modes: Vec<String> =
        sqlx::query_scalar("select data_mode from trial_ledger where sweep_id = $1")
            .bind(sweep)
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(modes, vec!["hybrid".to_string(); 3]);
    let trial = trial_at(&app, sweep, None, 30).await;
    let trial = run_folder(app.data_path(), owner, trial);
    let alone = run_folder(app.data_path(), owner, alone);
    assert_eq!(sources(&trial), walked());
    let written = bytes_of(&trial);
    assert!(
        written.iter().any(|(file, _)| file == RUN_FILE),
        "{trial:?}"
    );
    assert_eq!(written, bytes_of(&alone));
    app.stop().await;
}

#[tokio::test]
async fn a_hybrid_walk_forward_spans_both_sources_and_a_window_equals_its_hybrid_run() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let owner = caller_of(&app, "ann").await.id;
    let strategy = strategy_of(&app, &ann, swept()).await;
    let body = hybrid_sweep(walk_forward::body(strategy), "seconds");
    let sweep = posted(&app, &ann, &format!("{SWEEPS}/walk-forward"), body).await;
    let rows: Vec<(i32, String, String, bool, Value)> = sqlx::query_as(
        "select window_index, date_from::text, date_to::text, is_oos, metrics from runs \
         where sweep_id = $1 order by trial_index",
    )
    .bind(sweep)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let tested: Vec<(&str, &str, &str)> = rows
        .iter()
        .filter(|row| row.3)
        .map(|row| {
            let trained = rows.iter().find(|one| one.0 == row.0 && !one.3).unwrap();
            (trained.1.as_str(), row.1.as_str(), row.2.as_str())
        })
        .collect();
    assert_eq!(
        tested,
        [
            ("2026-07-29", "2026-07-30", "2026-07-30"),
            ("2026-07-30", "2026-07-31", "2026-07-31"),
            ("2026-07-31", "2026-10-19", "2026-10-19"),
            ("2026-10-19", "2026-10-20", "2026-10-20"),
        ]
    );
    for row in rows.iter().filter(|row| row.3) {
        assert_eq!(row.4["trades_dropped"], 0, "window {}", row.0);
    }
    let tested = rows.iter().find(|row| row.0 == 2 && row.3).unwrap();
    let trial: Uuid = sqlx::query_scalar(
        "select id from runs where sweep_id = $1 and window_index = 2 and is_oos",
    )
    .bind(sweep)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let mut alone = first_body(strategy, colour(), "seconds");
    alone["date_from"] = json!(tested.1);
    alone["date_to"] = json!(tested.2);
    let reply = post_run(&app, &ann, alone).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let alone: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, alone).await, ("done".to_string(), None));
    let trial = run_folder(app.data_path(), owner, trial);
    let alone = run_folder(app.data_path(), owner, alone);
    assert_eq!(
        sources(&trial),
        [(date!(2026 - 10 - 19), Some(DataSource::Archive))]
    );
    same_trades(&trial, &alone);
    app.stop().await;
}

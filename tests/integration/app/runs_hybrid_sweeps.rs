use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_hybrid::{first_body, sources, walked};
use crate::runs_ohlc::{candle_app, candle_week, colour, strategy_of};
use crate::runs_ohlc_sweeps::{bytes_of, posted, swept, trial_at};
use crate::sweeps::{SWEEPS, grid_body};
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::RUN_FILE;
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

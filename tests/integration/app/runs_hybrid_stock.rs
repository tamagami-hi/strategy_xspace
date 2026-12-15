use crate::app::{START, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_hybrid::{first_body, sources};
use crate::runs_ohlc::{adverse, code, strategy_of};
use crate::store_jobs::settled;
use crate::strategy::edited;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::daily::DataSource;
use std::path::Path;
use time::macros::date;
use uuid::Uuid;

pub(crate) async fn stock_app() -> TestApp {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let archive = fixtures.join("examples/matrix-runs/regular");
    let candles = fixtures.join("candles/SIDS");
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_CANDLES_DIR", candles.to_str()),
    ];
    TestApp::start_at(START, &changes).await
}

pub(crate) fn equity_from_0915(instrument: Value) -> Value {
    edited(|spec| {
        spec["underlying"] = json!({ "type": "stock", "symbol": "M&M" });
        spec["legs"].as_array_mut().unwrap().truncate(1);
        spec["legs"][0]["instrument"] = instrument;
        spec["legs"][0]["strike"] = Value::Null;
        spec["legs"][0]["risk"]["stop_loss"] = Value::Null;
        spec["legs"][0]["risk"]["target"] = Value::Null;
        spec["legs"][0]["reentry"] = Value::Null;
        spec["overall_risk"] = Value::Null;
        spec["filters"]["dte"] = Value::Null;
        spec["timing"] = json!({
            "entry": { "at": "09:15:00" },
            "exit_time": "09:17:00",
            "no_reentry_after": "09:17:00"
        });
    })
}

pub(crate) fn over_both_days(strategy: Uuid) -> Value {
    let mut body = first_body(strategy, adverse(), "minutes");
    body["date_from"] = json!("2026-10-29");
    body["date_to"] = json!("2026-10-30");
    body
}

#[tokio::test]
async fn a_stock_hybrid_run_runs_its_candle_day_and_its_archive_day() {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    sqlx::query(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, \
         verified, note) values ('M&M', 'equity', 1, '2026-10-01', 'test', true, 'test')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let strategy = strategy_of(&app, &admin, equity_from_0915(json!({ "type": "equity" }))).await;
    let posted = post_run(&app, &admin, over_both_days(strategy)).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(&app, "admin").await.id, run);
    let walked = [
        (date!(2026 - 10 - 29), Some(DataSource::Candles)),
        (date!(2026 - 10 - 30), Some(DataSource::Archive)),
    ];
    assert_eq!(sources(&folder), walked);
    let option = json!({ "type": "option", "side": "CE" });
    let mut on_options = equity_from_0915(option);
    on_options["legs"][0]["strike"] = json!({ "type": "strike_type", "selection": "ATM" });
    let options = strategy_of(&app, &admin, on_options).await;
    let refused = post_run(&app, &admin, over_both_days(options)).await;
    assert_eq!(
        code(&refused),
        (422, Some("validation_failed")),
        "{}",
        refused.text
    );
    assert_eq!(
        refused.body["error"]["details"][0]["problem"],
        "E_STOCK_OPTION"
    );
    app.stop().await;
}

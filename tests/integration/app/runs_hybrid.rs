use crate::app::{Auth, TestApp};
use crate::builder::{ended, examples};
use crate::check_run::{DUMP, Files, check_run_with};
use crate::db::TestDatabase;
use crate::isolation::caller_of;
use crate::runs::{RUNS, builder_jobs, post_run};
use crate::runs_ohlc::{candle_app, candle_week, code, colour, ohlc_body, put_credit, strategy_of};
use crate::sweeps::SWEEPS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::WARM_UP_RESTARTED;
use ssp_core::registry::candles::register_candles;
use ssp_core::registry::register::register_archive;
use ssp_core::registry::writer::RegistryWriter;
use ssp_core::results::daily::{DAILY_FILE, DailyRow, DataSource};
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::table::read_table;
use std::path::Path;
use time::Date;
use time::macros::date;
use uuid::Uuid;

const FROM: &str = "2026-07-29";
const TO: &str = "2026-10-20";

fn hybrid_body(strategy: Uuid, candles: Value) -> Value {
    first_body(strategy, candles, "seconds")
}

fn first_body(strategy: Uuid, mut candles: Value, first: &str) -> Value {
    if candles.is_object() {
        candles["prefer"] = json!(first);
    }
    let mut body = ohlc_body(strategy, candles);
    body["date_from"] = json!(FROM);
    body["date_to"] = json!(TO);
    body["data_mode"] = json!("hybrid");
    body["fill_model"] = json!("next_touch");
    body
}

fn sources(folder: &Path) -> Vec<(Date, Option<DataSource>)> {
    let days: Vec<DailyRow> = read_table(&folder.join(DAILY_FILE)).unwrap();
    days.iter().map(|day| (day.date, day.data_source)).collect()
}

fn walked() -> Vec<(Date, Option<DataSource>)> {
    let candles = [
        date!(2026 - 07 - 29),
        date!(2026 - 07 - 30),
        date!(2026 - 07 - 31),
    ];
    let seconds = [date!(2026 - 10 - 19), date!(2026 - 10 - 20)];
    let on = |source: DataSource| move |date: &Date| (*date, Some(source));
    let mut walked: Vec<_> = candles.iter().map(on(DataSource::Candles)).collect();
    walked.extend(seconds.iter().map(on(DataSource::Archive)));
    walked
}

#[tokio::test]
async fn a_hybrid_run_is_accepted_and_each_day_names_its_source() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    let posted = post_run(&app, &ann, hybrid_body(strategy, colour())).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let read = app
        .call(Method::GET, &format!("{RUNS}/{run}"), &ann, None)
        .await;
    let fields = [
        "data_mode",
        "bar_timeframe",
        "fill_model",
        "fill_delay_seconds",
    ];
    let echoed: Vec<&Value> = fields.iter().map(|field| &read.body[field]).collect();
    let want = [json!("hybrid"), json!("1m"), json!("next_touch"), json!(1)];
    assert_eq!(echoed, want.iter().collect::<Vec<_>>(), "{}", read.text);
    let stored = json!({ "path": "colour", "slippage_paise": 50, "iv": null, "prefer": "seconds" });
    assert_eq!(read.body["candles"], stored);
    let folder = run_folder(app.data_path(), caller_of(&app, "ann").await.id, run);
    assert_eq!(sources(&folder), walked());
    app.stop().await;
}

async fn refused(app: &TestApp, auth: &Auth, body: Value) -> (u16, Option<String>, String) {
    let reply = post_run(app, auth, body).await;
    let (status, found) = code(&reply);
    (status, found.map(String::from), reply.text)
}

#[tokio::test]
async fn a_hybrid_run_takes_candles_a_per_second_fill_model_and_a_remembering_expression() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let (status, found, text) = refused(&app, &admin, hybrid_body(strategy, Value::Null)).await;
    assert_eq!(
        (status, found.as_deref()),
        (400, Some("validation_failed")),
        "{text}"
    );
    assert!(text.contains("\"candles\""), "{text}");
    let mut bar_open = hybrid_body(strategy, colour());
    bar_open["fill_model"] = json!("next_bar_open");
    let (status, found, text) = refused(&app, &admin, bar_open).await;
    assert_eq!(
        (status, found.as_deref()),
        (400, Some("validation_failed")),
        "{text}"
    );
    assert!(text.contains("\"fill_model\""), "{text}");
    let mut spec = put_credit();
    spec["timing"]["entry"] = json!({ "between": ["09:20:00", "15:00:00"] });
    spec["entry"] = json!({ "type": "condition", "expr": "ema(spot, 4) > 0", "max_entries": 1 });
    assert_eq!(builder_jobs(&app).await, 0);
    let remembering = strategy_of(&app, &admin, spec).await;
    let posted = post_run(&app, &admin, hybrid_body(remembering, colour())).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(&app, "admin").await.id, run);
    assert_eq!(sources(&folder), walked());
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    let restarted: Vec<Date> = events
        .iter()
        .filter(|event| event.kind == WARM_UP_RESTARTED)
        .map(|event| event.date)
        .collect();
    assert_eq!(restarted, [date!(2026 - 10 - 19)]);
    app.stop().await;
}

#[tokio::test]
async fn a_hybrid_run_names_the_type_it_takes_first_and_runs_minutes_first() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    let mut unnamed = hybrid_body(strategy, colour());
    unnamed["candles"]["prefer"] = Value::Null;
    let (status, found, text) = refused(&app, &ann, unnamed).await;
    assert_eq!(
        (status, found.as_deref()),
        (400, Some("validation_failed")),
        "{text}"
    );
    assert!(text.contains("\"candles.prefer\""), "{text}");
    let mut on_candles = colour();
    on_candles["prefer"] = json!("minutes");
    let (status, _, text) = refused(&app, &ann, ohlc_body(strategy, on_candles)).await;
    assert_eq!(status, 400, "{text}");
    assert!(text.contains("only a hybrid run takes prefer"), "{text}");
    let posted = post_run(&app, &ann, first_body(strategy, colour(), "minutes")).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let read = app
        .call(Method::GET, &format!("{RUNS}/{run}"), &ann, None)
        .await;
    assert_eq!(
        read.body["candles"]["prefer"],
        json!("minutes"),
        "{}",
        read.text
    );
    let folder = run_folder(app.data_path(), caller_of(&app, "ann").await.id, run);
    assert_eq!(sources(&folder), walked());
    app.stop().await;
}

#[tokio::test]
async fn a_hybrid_sweep_is_refused_by_name() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let mut spec = put_credit();
    spec["parameters"] = json!({
        "sl_pct": { "value": 30, "sweep": { "from": 10, "to": 30, "step": 10 } }
    });
    spec["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": { "param": "sl_pct" } });
    let strategy = strategy_of(&app, &admin, spec).await;
    let mut body = hybrid_body(strategy, colour());
    body["kind"] = json!("grid");
    body["objective"] = json!("net_pnl");
    let reply = app.call(Method::POST, SWEEPS, &admin, Some(body)).await;
    assert_eq!(code(&reply), (422, Some("unconfigured")), "{}", reply.text);
    assert!(reply.text.contains("a hybrid sweep"), "{}", reply.text);
    app.stop().await;
}

#[tokio::test]
async fn check_run_walks_a_hybrid_range_over_the_archive_and_the_candles() {
    let (database, pool) = TestDatabase::migrated().await;
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&pool).await.unwrap();
    database.drop(Some(pool)).await;
    let files = Files::new();
    let admin = files.write("admin-rows.json", &rows);
    let strategy = files.write("put-credit.json", &put_credit());
    let registry = files.out().join("registry");
    std::fs::create_dir_all(&registry).unwrap();
    let mut writer = RegistryWriter::open(&registry).unwrap();
    register_archive(&examples(), &mut writer).unwrap();
    register_candles(&candle_week(), &mut writer).unwrap();
    drop(writer);
    let root = candle_week().display().to_string();
    let flags = [
        "--candles",
        root.as_str(),
        "--path",
        "colour",
        "--slippage-paise",
        "50",
        "--hybrid",
        "--minutes-first",
    ];
    let out = files.out();
    let (code, report, stderr) = check_run_with(
        [&registry, &admin, &strategy, &out],
        (FROM, TO),
        None,
        &flags,
    );
    assert_eq!(code, Some(0), "{stderr} {report}");
    assert_eq!(report["days_total"], json!(5), "{report}");
    assert_eq!(sources(&out.join("run")), walked());
    let labels = report["base"]["metrics"]["labels"].to_string();
    assert!(
        labels
            .contains("Hybrid, minutes first (PRJ-17): 3 days on FYERS candles, 2 days per second"),
        "{report}"
    );
}

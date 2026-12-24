use crate::app::{Auth, START, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::{RUNS, builder_jobs, post_run};
use crate::runs_hybrid::{FROM, TO, first_body, sources};
use crate::runs_hybrid_stock::equity_from_0915;
use crate::runs_ohlc::{adverse, candle_app, candle_week, ohlc_body, put_credit, strategy_of};
use crate::store_jobs::settled;
use crate::sweeps::SWEEPS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::not_run::DAYS_NOT_RUN_FILE;
use ssp_core::results::daily::DataSource;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use time::Date;
use time::macros::date;
use uuid::Uuid;

const CANDLES_ALONE: &str =
    "only the minute candles hold these days; this run reads the archive's seconds alone";
const ARCHIVE_ALONE: &str =
    "only the archive holds these days, per second; this run reads minute candles alone";
const FUTURES_ALONE: &str =
    "the minute candles of these days hold only its futures, and the strategy trades its cash";

fn over_both(mut body: Value) -> Value {
    body["date_from"] = json!(FROM);
    body["date_to"] = json!(TO);
    body
}

fn per_second(strategy: Uuid) -> Value {
    let mut body = over_both(ohlc_body(strategy, Value::Null));
    body["data_mode"] = json!("per_second");
    body["bar_timeframe"] = Value::Null;
    body["fill_model"] = json!("next_touch");
    body.as_object_mut().unwrap().remove("candles");
    body
}

struct Ran {
    walked: Vec<(Date, Option<DataSource>)>,
    not_run: Value,
}

async fn ran(app: &TestApp, auth: &Auth, name: &str, body: Value) -> Ran {
    let posted = post_run(app, auth, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    read(app, auth, name, run).await
}

async fn read(app: &TestApp, auth: &Auth, name: &str, run: Uuid) -> Ran {
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let owner = caller_of(app, name).await.id;
    let path = format!("{RUNS}/{run}/daily");
    let daily = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(daily.status, 200, "{}", daily.text);
    Ran {
        walked: sources(&run_folder(app.data_path(), owner, run)),
        not_run: daily.body["not_run"].clone(),
    }
}

fn on(source: DataSource, dates: &[Date]) -> Vec<(Date, Option<DataSource>)> {
    dates.iter().map(|date| (*date, Some(source))).collect()
}

const CANDLE_DAYS: [Date; 3] = [
    date!(2026 - 07 - 29),
    date!(2026 - 07 - 30),
    date!(2026 - 07 - 31),
];
const ARCHIVE_DAYS: [Date; 2] = [date!(2026 - 10 - 19), date!(2026 - 10 - 20)];

#[tokio::test]
async fn an_index_run_reads_its_own_source_alone_and_names_the_days_the_other_holds() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;

    let seconds = ran(&app, &admin, "admin", per_second(strategy)).await;
    assert_eq!(seconds.walked, on(DataSource::Archive, &ARCHIVE_DAYS));
    let dates: Vec<String> = CANDLE_DAYS.iter().map(Date::to_string).collect();
    let named = json!([{ "reason": "only_candles", "detail": CANDLES_ALONE, "dates": dates }]);
    assert_eq!(seconds.not_run, named);

    let minutes = over_both(ohlc_body(strategy, adverse()));
    let minutes = ran(&app, &admin, "admin", minutes).await;
    assert_eq!(minutes.walked, on(DataSource::Candles, &CANDLE_DAYS));
    let dates: Vec<String> = ARCHIVE_DAYS.iter().map(Date::to_string).collect();
    let named = json!([{ "reason": "only_archive", "detail": ARCHIVE_ALONE, "dates": dates }]);
    assert_eq!(minutes.not_run, named);

    let both = first_body(strategy, adverse(), "seconds");
    let both = ran(&app, &admin, "admin", both).await;
    assert_eq!(both.walked.len(), 5);
    assert_eq!(both.not_run, Value::Null);
    app.stop().await;
}

fn with_a_futures_only_day() -> TempDir {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/SIDS");
    let held = tempfile::tempdir().unwrap();
    for file in files_under(&fixtures) {
        let target = held.path().join(file.strip_prefix(&fixtures).unwrap());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(&file, &target).unwrap();
    }
    let futures = held.path().join("1MIN/FUTURES/NSE/M_M/2026");
    fs::copy(
        futures.join("2026-10-29.bin.zst"),
        futures.join("2026-10-28.bin.zst"),
    )
    .unwrap();
    held
}

fn files_under(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path());
    entries
        .flat_map(|path| match path.is_dir() {
            true => files_under(&path),
            false => vec![path],
        })
        .collect()
}

#[tokio::test]
async fn an_equity_minutes_run_names_the_day_that_has_only_futures_and_changes_nothing() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/matrix-runs/regular");
    let candles = with_a_futures_only_day();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_CANDLES_DIR", candles.path().to_str()),
    ];
    let app = TestApp::start_at(START, &changes).await;
    let admin = app.admin().await;
    settled(&app).await;
    sqlx::query(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, \
         verified, note) values ('M&M', 'equity', 1, '2026-10-01', 'test', true, 'test')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let equity = equity_from_0915(json!({ "type": "equity" }));
    let strategy = strategy_of(&app, &admin, equity).await;
    let mut body = ohlc_body(strategy, adverse());
    body["date_from"] = json!("2026-10-28");
    body["date_to"] = json!("2026-10-30");
    let run = ran(&app, &admin, "admin", body).await;
    assert_eq!(
        run.walked,
        on(DataSource::Candles, &[date!(2026 - 10 - 29)])
    );
    let named = json!([
        { "reason": "only_archive", "detail": ARCHIVE_ALONE, "dates": ["2026-10-30"] },
        { "reason": "other_instruments", "detail": FUTURES_ALONE, "dates": ["2026-10-28"] },
    ]);
    assert_eq!(run.not_run, named);
    app.stop().await;
}

#[tokio::test]
async fn a_sweep_s_trial_and_a_hold_out_s_spend_name_the_days_they_left_too() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let spec = crate::strategy::edited(|_| {});
    let swept = strategy_of(&app, &admin, spec).await;
    let mut body = per_second(swept);
    body["kind"] = json!("grid");
    body["objective"] = json!("net_pnl");
    let posted = app.call(Method::POST, SWEEPS, &admin, Some(body)).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let sweep: Uuid = posted.body["sweep_id"].as_str().unwrap().parse().unwrap();
    let trial: Uuid = sqlx::query_scalar("select id from runs where sweep_id = $1 limit 1")
        .bind(sweep)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let trial = read(&app, &admin, "admin", trial).await;
    assert_eq!(trial.walked, on(DataSource::Archive, &ARCHIVE_DAYS));
    assert_eq!(
        trial.not_run[0]["reason"], "only_candles",
        "{}",
        trial.not_run
    );

    let lock = format!("/api/v1/strategies/{strategy}/holdout");
    let range = json!({ "from_date": FROM, "to_date": TO });
    let locked = app.call(Method::POST, &lock, &admin, Some(range)).await;
    let holdout = locked.body["holdout_id"].as_str().unwrap();
    let spend = json!({
        "strategy_version": 1, "name": "the last look", "data_mode": "ohlc",
        "bar_timeframe": "1m", "fill_model": "next_bar_open", "capital_paise": null,
        "brokerage_plan_id": null, "include_untrusted_days": false, "candles": adverse(),
    });
    let path = format!("/api/v1/holdouts/{holdout}/spend");
    let reply = app.call(Method::POST, &path, &admin, Some(spend)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    let spent = read(&app, &admin, "admin", run).await;
    assert_eq!(spent.walked, on(DataSource::Candles, &CANDLE_DAYS));
    assert_eq!(
        spent.not_run[0]["reason"], "only_archive",
        "{}",
        spent.not_run
    );
    app.stop().await;
}

#[tokio::test]
async fn an_unreadable_list_of_the_days_left_costs_no_other_answer() {
    let done = crate::results::done_run().await;
    let whole = crate::results::get(&done, &done.owner, "daily").await;
    fs::write(done.folder.join(DAYS_NOT_RUN_FILE), b"{ torn").unwrap();
    let read = crate::results::get(&done, &done.owner, "daily").await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["days"], whole.body["days"]);
    let named = &read.body["not_run"][0];
    assert_eq!(
        (&named["reason"], &named["dates"]),
        (&json!("unread"), &json!([]))
    );
    let detail = named["detail"].as_str().unwrap();
    assert!(
        detail.starts_with("the list of the days this run left out could not be read: "),
        "{detail}"
    );
    done.app.stop().await;
}

#[tokio::test]
async fn no_route_chooses_a_source_that_was_not_asked_for() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let lock = format!("/api/v1/strategies/{strategy}/holdout");
    let range = json!({ "from_date": "2026-10-19", "to_date": "2026-10-20" });
    let locked = app.call(Method::POST, &lock, &admin, Some(range)).await;
    let spend = format!(
        "/api/v1/holdouts/{}/spend",
        locked.body["holdout_id"].as_str().unwrap()
    );
    let split = json!({
        "in_sample_days": 1, "out_of_sample_days": 1, "step_days": 1, "anchored": false,
    });
    for path in [
        RUNS.to_string(),
        SWEEPS.to_string(),
        format!("{SWEEPS}/walk-forward"),
        spend,
    ] {
        let mut body = over_both(ohlc_body(strategy, adverse()));
        if path.starts_with(SWEEPS) {
            body["kind"] = json!("grid");
            body["objective"] = json!("net_pnl");
        }
        if path.ends_with("walk-forward") {
            body["split"] = split.clone();
        }
        if path.ends_with("spend") {
            let fields = body.as_object_mut().unwrap();
            for dated in ["date_from", "date_to", "strategy_id", "benchmark_sharpe"] {
                fields.remove(dated);
            }
        }
        let unnamed = {
            let mut body = body.clone();
            body.as_object_mut().unwrap().remove("data_mode");
            body
        };
        let reply = app.call(Method::POST, &path, &admin, Some(unnamed)).await;
        assert_eq!(reply.status, 400, "{path}: {}", reply.text);
        assert!(reply.text.contains("data_mode"), "{path}: {}", reply.text);
        body["data_mode"] = json!("per_second");
        body["bar_timeframe"] = Value::Null;
        body["fill_model"] = json!("next_touch");
        let reply = app.call(Method::POST, &path, &admin, Some(body)).await;
        assert_eq!(reply.status, 400, "{path}: {}", reply.text);
        assert!(
            reply
                .text
                .contains("only an ohlc or a hybrid run takes candles"),
            "{path}: {}",
            reply.text
        );
    }
    assert_eq!(builder_jobs(&app).await, 0);
    app.stop().await;
}

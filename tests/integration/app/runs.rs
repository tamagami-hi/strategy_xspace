use crate::app::{Auth, Reply, TestApp};
use crate::archive::fixtures;
use crate::strategy::{create, edited, example_a};
use reqwest::Method;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

pub const RUNS: &str = "/api/v1/runs";
const FRIDAY_10: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);

pub async fn started_at(at: OffsetDateTime) -> TestApp {
    let archive = fixtures();
    let root = archive.to_str().unwrap();
    TestApp::start_held(at, &[("SSP_ARCHIVE_DIR", Some(root))]).await
}

pub async fn started() -> TestApp {
    started_at(FRIDAY_10).await
}

pub async fn strategy_of(app: &TestApp, auth: &Auth, name: &str, underlying: &str) -> Uuid {
    let spec = edited(|spec| spec["underlying"]["name"] = json!(underlying));
    let reply = create(app, auth, name, spec).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["id"].as_str().unwrap().parse().unwrap()
}

pub fn run_body(strategy: Uuid, from: &str, to: &str) -> Value {
    json!({
        "strategy_id": strategy, "strategy_version": 1, "name": "straddle",
        "date_from": from, "date_to": to,
        "data_mode": "per_second", "bar_timeframe": null, "fill_model": "next_touch",
        "capital_paise": 50_000_000, "brokerage_plan_id": null, "include_untrusted_days": false,
    })
}

pub async fn post_run(app: &TestApp, auth: &Auth, body: Value) -> Reply {
    app.call(Method::POST, RUNS, auth, Some(body)).await
}

pub async fn builder_jobs(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from jobs where kind = 'builder_run'")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

fn problems(reply: &Reply) -> Vec<(&str, &str)> {
    let details = reply.body["error"]["details"].as_array().unwrap();
    details
        .iter()
        .map(|detail| {
            let path = detail["path"].as_str().unwrap();
            (path, detail["problem"].as_str().unwrap())
        })
        .collect()
}

#[tokio::test]
async fn a_run_is_queued_as_a_builder_job_with_the_fields_it_was_given() {
    let app = started().await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, "straddle", "NIFTY").await;
    let reply = post_run(&app, &ann, run_body(strategy, "2026-09-01", "2026-10-29")).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    let job: Uuid = reply.body["job_id"].as_str().unwrap().parse().unwrap();
    let close = datetime!(2026-10-30 15:40 +05:30).unix_timestamp() * 1000;
    assert_eq!(
        (
            &reply.body["position_in_queue"],
            &reply.body["starts_after_ts"]
        ),
        (&json!(0), &json!(close))
    );
    let stored: (
        String,
        String,
        i32,
        String,
        String,
        Option<i64>,
        bool,
        String,
    ) = sqlx::query_as(
        "select r.name, r.kind, r.strategy_version, r.data_mode, r.fill_model, \
             r.capital_paise, r.include_untrusted_days, r.status from runs r where r.id = $1",
    )
    .bind(run)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let want = ("straddle", "run", 1, "per_second", "next_touch");
    assert_eq!(
        (
            stored.0.as_str(),
            stored.1.as_str(),
            stored.2,
            stored.3.as_str(),
            stored.4.as_str()
        ),
        want
    );
    assert_eq!(
        (stored.5, stored.6, stored.7.as_str()),
        (Some(50_000_000), false, "queued")
    );
    let queued: (String, Value, String, Option<Uuid>) =
        sqlx::query_as("select kind, target, status, owner_id from jobs where id = $1")
            .bind(job)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let ann_id = crate::isolation::caller_of(&app, "ann").await.id;
    assert_eq!(
        queued,
        (
            "builder_run".to_string(),
            json!({ "run_id": run }),
            "queued".to_string(),
            Some(ann_id)
        )
    );
    let second = post_run(&app, &ann, run_body(strategy, "2026-09-01", "2026-09-01")).await;
    assert_eq!(second.body["position_in_queue"], 1, "{}", second.text);
    app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_inside_the_session_a_run_is_accepted_and_starts_after_the_close() {
    let app = started_at(FRIDAY_10).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let reply = post_run(&app, &admin, run_body(strategy, "2026-09-01", "2026-10-29")).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let close = datetime!(2026-10-30 15:40 +05:30).unix_timestamp() * 1000;
    assert_eq!(reply.body["starts_after_ts"], close);
    app.stop().await;
}

#[tokio::test]
async fn a_range_the_catalogue_cannot_back_is_not_backtestable_and_makes_no_job() {
    let app = started().await;
    let admin = app.admin().await;
    let nifty = strategy_of(&app, &admin, "nifty", "NIFTY").await;
    let untrusted = run_body(nifty, "2026-08-27", "2026-08-31");
    let refused = post_run(&app, &admin, untrusted.clone()).await;
    assert_eq!(
        code(&refused),
        (422, Some("not_backtestable")),
        "{}",
        refused.text
    );
    let path = "/api/v1/market/underlyings?from=2026-08-27&to=2026-08-31";
    let catalogue = app.call(Method::GET, path, &admin, None).await;
    let entry = catalogue.body["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == "NIFTY")
        .unwrap();
    let reasons = &entry["instruments"][1]["reasons"];
    assert_eq!(reasons[0]["code"], "no_trusted_days");
    assert_eq!(&refused.body["error"]["details"], reasons);
    let mut asked = untrusted;
    asked["include_untrusted_days"] = json!(true);
    assert_eq!(post_run(&app, &admin, asked).await.status, 202);
    let vix = strategy_of(&app, &admin, "INDIAVIX", "INDIAVIX").await;
    let refused = post_run(&app, &admin, run_body(vix, "2026-09-01", "2026-10-29")).await;
    assert_eq!(code(&refused), (422, Some("not_backtestable")));
    assert_eq!(
        refused.body["error"]["details"][0]["code"],
        "no_tradable_instrument"
    );
    let absent = strategy_of(&app, &admin, "FINNIFTY", "FINNIFTY").await;
    let refused = post_run(&app, &admin, run_body(absent, "2026-09-01", "2026-10-29")).await;
    assert_eq!(
        code(&refused),
        (422, Some("validation_failed")),
        "{}",
        refused.text
    );
    assert_eq!(problems(&refused), [("/underlying/name", "E_UNDERLYING")]);
    assert_eq!(builder_jobs(&app).await, 1);
    app.stop().await;
}

#[tokio::test]
async fn the_data_mode_and_bar_timeframe_are_checked_before_a_job_is_made() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let asked = |mode: &str, timeframe: Value| {
        let mut body = run_body(strategy, "2026-09-01", "2026-10-29");
        body["data_mode"] = json!(mode);
        body["bar_timeframe"] = timeframe;
        if mode == "ohlc" {
            body["fill_model"] = json!("next_bar_open");
            body["candles"] = json!({ "path": "adverse", "slippage_paise": 50 });
        }
        body
    };
    for (mode, timeframe) in [("per_second", json!("5m")), ("ohlc", Value::Null)] {
        let refused = post_run(&app, &admin, asked(mode, timeframe)).await;
        assert_eq!(code(&refused), (422, Some("validation_failed")), "{mode}");
        assert_eq!(problems(&refused), [("/bar_timeframe", "E_BAR_TIMEFRAME")]);
    }
    let refused = post_run(&app, &admin, asked("ohlc", json!("5m"))).await;
    assert_eq!(code(&refused), (422, Some("unconfigured")), "ohlc");
    let refused = post_run(&app, &admin, asked("hybrid", json!("1m"))).await;
    assert_eq!(code(&refused), (400, Some("validation_failed")), "hybrid");
    assert!(
        refused.text.contains("a hybrid run takes candles"),
        "{}",
        refused.text
    );
    assert_eq!(builder_jobs(&app).await, 0);
    app.stop().await;
}

#[tokio::test]
async fn same_touch_and_ltp_are_queued_and_next_bar_open_stays_an_ohlc_model() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let with_model = |fill_model: &str| {
        let mut body = run_body(strategy, "2026-09-01", "2026-10-29");
        body["fill_model"] = json!(fill_model);
        body
    };
    for fill_model in ["same_touch", "ltp"] {
        let accepted = post_run(&app, &admin, with_model(fill_model)).await;
        assert_eq!(accepted.status, 202, "{fill_model}: {}", accepted.text);
        let run: Uuid = accepted.body["run_id"].as_str().unwrap().parse().unwrap();
        let stored: String = sqlx::query_scalar("select fill_model from runs where id = $1")
            .bind(run)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(stored, fill_model);
    }
    let refused = post_run(&app, &admin, with_model("next_bar_open")).await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert_eq!(builder_jobs(&app).await, 2);
    app.stop().await;
}

#[tokio::test]
async fn a_run_touching_a_locked_hold_out_is_refused_and_a_spent_one_is_not() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let admin_id = crate::isolation::caller_of(&app, "admin").await.id;
    sqlx::query(
        "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at) \
         values ($1, $2, $3, '2026-10-01', '2026-10-29', now())",
    )
    .bind(Uuid::now_v7())
    .bind(admin_id)
    .bind(strategy)
    .execute(&app.pool)
    .await
    .unwrap();
    let touching = post_run(&app, &admin, run_body(strategy, "2026-09-01", "2026-10-29")).await;
    assert_eq!(
        code(&touching),
        (409, Some("holdout_locked")),
        "{}",
        touching.text
    );
    assert_eq!(
        touching.body["error"]["details"],
        json!([{"from_date": "2026-10-01", "to_date": "2026-10-29"}])
    );
    let before = post_run(&app, &admin, run_body(strategy, "2026-09-01", "2026-09-30")).await;
    assert_eq!(before.status, 202, "{}", before.text);
    sqlx::query("update holdouts set spent_at = now()")
        .execute(&app.pool)
        .await
        .unwrap();
    let after = post_run(&app, &admin, run_body(strategy, "2026-09-01", "2026-10-29")).await;
    assert_eq!(after.status, 202, "{}", after.text);
    app.stop().await;
}

async fn benchmark_shown(app: &TestApp, auth: &Auth, reply: &Reply) -> (Option<f64>, Value) {
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    let detail = app
        .call(Method::GET, &format!("{RUNS}/{run}"), auth, None)
        .await;
    let stored = sqlx::query_scalar("select benchmark_sharpe from runs where id = $1")
        .bind(run)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    (stored, detail.body["benchmark_sharpe"].clone())
}

#[tokio::test]
async fn a_run_keeps_the_benchmark_it_was_given_and_shows_it_and_a_run_with_none_shows_null() {
    let app = started().await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, "straddle", "NIFTY").await;
    let mut body = run_body(strategy, "2026-09-01", "2026-10-29");
    let plain = post_run(&app, &ann, body.clone()).await;
    body["benchmark_sharpe"] = json!(-0.5);
    let set = post_run(&app, &ann, body).await;
    let shown = benchmark_shown(&app, &ann, &set).await;
    assert_eq!(shown, (Some(-0.5), json!(-0.5)));
    let shown = benchmark_shown(&app, &ann, &plain).await;
    assert_eq!(shown, (None, Value::Null));
    assert_eq!(builder_jobs(&app).await, 2);
    app.stop().await;
}

#[tokio::test]
async fn a_benchmark_that_is_not_a_number_is_refused_and_makes_no_job() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let mut body = run_body(strategy, "2026-09-01", "2026-10-29");
    body["benchmark_sharpe"] = json!("high");
    let refused = post_run(&app, &admin, body).await;
    assert_eq!(code(&refused).0, 400, "{}", refused.text);
    assert_eq!(builder_jobs(&app).await, 0);
    app.stop().await;
}

#[tokio::test]
async fn a_malformed_run_is_refused_naming_each_field() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let mut body = run_body(strategy, "2026-09-01", "2026-10-29");
    for (field, value) in [
        ("name", json!(" ")),
        ("data_mode", json!("ticks")),
        ("fill_model", json!("mid")),
        ("capital_paise", json!(0)),
        ("bar_timeframe", json!("7m")),
        ("brokerage_plan_id", json!(9999)),
    ] {
        body[field] = value;
    }
    let refused = post_run(&app, &admin, body).await;
    assert_eq!(
        code(&refused),
        (400, Some("validation_failed")),
        "{}",
        refused.text
    );
    let paths: Vec<&str> = problems(&refused).iter().map(|(path, _)| *path).collect();
    let want = [
        "name",
        "data_mode",
        "bar_timeframe",
        "fill_model",
        "capital_paise",
        "brokerage_plan_id",
    ];
    assert_eq!(paths, want);
    let mut backwards = run_body(strategy, "2026-10-29", "2026-09-01");
    let reply = post_run(&app, &admin, backwards.clone()).await;
    assert_eq!(problems(&reply), [("date_from", "after date_to")]);
    backwards["date_to"] = json!("someday");
    let reply = post_run(&app, &admin, backwards).await;
    assert_eq!(problems(&reply), [("date_to", "not a date (YYYY-MM-DD)")]);
    let mut bars = run_body(strategy, "2026-09-01", "2026-10-29");
    bars["fill_model"] = json!("next_bar_open");
    let reply = post_run(&app, &admin, bars).await;
    let fills = problems(&reply);
    assert_eq!(fills.len(), 1, "{}", reply.text);
    assert_eq!(fills[0].0, "fill_model");
    assert_eq!(builder_jobs(&app).await, 0);
    app.stop().await;
}

#[tokio::test]
async fn without_an_archive_a_run_is_unconfigured() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let spec = example_a();
    let created = create(&app, &admin, "straddle", spec).await;
    let strategy: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    let reply = post_run(&app, &admin, run_body(strategy, "2026-09-01", "2026-10-29")).await;
    assert_eq!(code(&reply), (422, Some("unconfigured")), "{}", reply.text);
    assert_eq!(builder_jobs(&app).await, 0);
    app.stop().await;
}

use crate::app::{Auth, Reply, START, TestApp};
use crate::archive::fixtures;
use crate::builder::scans_done;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::WIRE_ORDER;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use std::time::Duration as Wait;
use time::macros::{date, datetime};
use time::{Date, Duration, OffsetDateTime};

mod alerts;
mod alerts_crossing;
mod as_a_run;
mod attached;
mod book;
mod book_candle_futures;
mod book_candles;
mod book_charges;
mod book_futures;
mod book_import;
mod book_keyed;
mod book_margin;
mod book_seek;
mod book_shown;
mod book_undo;
mod books_end;
pub mod candles;
mod candles_lines;
mod candles_series;
mod candles_split;
mod candles_stock;
mod candles_strategy;
mod chain;
mod closed;
mod day_end;
mod expressions;
mod heard;
mod hold_switch;
mod hybrid_days;
mod iv;
mod lagging;
mod left_out_by;
mod leg_rows;
mod leg_rules;
mod leg_rules_candles;
mod levels;
mod limits;
mod margin;
mod market_hours;
mod not_applied;
mod own_iv;
mod payoff;
mod plan;
mod prior_range;
mod series;
mod slippage;
mod special;
mod spike;
mod stock_refused;
mod stock_strategy;
mod stocks;
mod straddle_vwap;
mod stream;
mod untrusted;

pub use heard::{Heard, listen, state_after, until, until_at, until_state};

pub const REPLAYS: &str = "/api/v1/replays";
const DAY: &str = "2026-08-27";
const FRIDAY_MORNING: OffsetDateTime = datetime!(2026-10-30 11:00:00 +05:30);

pub async fn app_at(at: OffsetDateTime) -> TestApp {
    let archive = fixtures();
    let app = TestApp::start_at(at, &[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await;
    scans_seen(&app).await;
    app
}

fn grid_of(date: Date) -> Vec<u64> {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = DayColumns::open(&fixtures(), nifty, date, &WIRE_ORDER).unwrap();
    (0..day.len()).map(|frame| day.second(frame)).collect()
}

pub async fn open(app: &TestApp, auth: &Auth) -> Reply {
    let body = json!({"date": DAY, "underlying": "NIFTY"});
    app.call(Method::POST, REPLAYS, auth, Some(body)).await
}

pub async fn opened(app: &TestApp, auth: &Auth) -> String {
    let reply = open(app, auth).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["replay_id"].as_str().unwrap().to_string()
}

pub async fn control(app: &TestApp, auth: &Auth, id: &str, body: Value) -> Reply {
    let path = format!("{REPLAYS}/{id}/control");
    app.call(Method::POST, &path, auth, Some(body)).await
}

async fn state_of(app: &TestApp, auth: &Auth, id: &str) -> Reply {
    let path = format!("{REPLAYS}/{id}");
    app.call(Method::GET, &path, auth, None).await
}

pub async fn scans_seen(app: &TestApp) {
    tokio::time::timeout(Wait::from_secs(30), async {
        while scans_done(app).await == 0 {
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .expect("the archive was never scanned");
}

pub async fn run_clock(app: &TestApp, steps: usize, step: Duration) {
    for _ in 0..steps {
        app.clock.advance(step);
        tokio::time::sleep(Wait::from_millis(25)).await;
    }
}

#[tokio::test]
async fn a_replay_opens_paused_on_its_first_second_with_the_day_s_grid() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let reply = open(&app, &admin).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let seconds = grid_of(date!(2026 - 08 - 27));
    let grid = &reply.body["grid"];
    assert_eq!(grid["first_ts"], seconds[0] * 1_000);
    assert_eq!(grid["last_ts"], seconds[seconds.len() - 1] * 1_000);
    assert_eq!(grid["seconds"], seconds.len());
    let expected: Vec<Value> = seconds
        .windows(2)
        .filter(|pair| pair[1] > pair[0] + 1)
        .map(|pair| json!([(pair[0] + 1) * 1_000, (pair[1] - 1) * 1_000]))
        .collect();
    assert_eq!(grid["gaps"], json!(expected));
    let id = reply.body["replay_id"].as_str().unwrap();
    let state = state_of(&app, &admin, id).await;
    assert_eq!(state.status, 200, "{}", state.text);
    assert_eq!(state.body["ts"], seconds[0] * 1_000);
    assert_eq!(state.body["speed"], 1);
    assert_eq!(state.body["playing"], false);
    assert!(state.body["spot_paise"].is_i64(), "{}", state.text);
    assert_eq!(state.body["positions"], json!([]));
    app.stop().await;
}

#[tokio::test]
async fn play_pause_seek_speed_and_step_answer_the_state_they_leave() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let seconds = grid_of(date!(2026 - 08 - 27));
    let target = seconds[seconds.len() / 2] * 1_000;
    let moved = control(&app, &admin, &id, json!({"action": "seek", "ts": target})).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    assert_eq!(moved.body["state"]["ts"], target);
    let stepped = control(&app, &admin, &id, json!({"action": "step", "seconds": 3})).await;
    assert_eq!(stepped.body["state"]["ts"], target + 3_000);
    let faster = control(&app, &admin, &id, json!({"action": "speed", "speed": 30})).await;
    assert_eq!(faster.body["state"]["speed"], 30);
    let playing = control(&app, &admin, &id, json!({"action": "play"})).await;
    assert_eq!(playing.body["state"]["playing"], true);
    let refused = control(&app, &admin, &id, json!({"action": "step"})).await;
    assert_eq!(refused.status, 409, "{}", refused.text);
    let paused = control(&app, &admin, &id, json!({"action": "pause"})).await;
    assert_eq!(paused.body["state"]["playing"], false);
    app.stop().await;
}

#[tokio::test]
async fn a_control_out_of_bounds_or_unknown_is_refused_and_moves_nothing() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let before = state_of(&app, &admin, &id).await.body;
    for body in [
        json!({"action": "seek", "ts": 1_000}),
        json!({"action": "seek"}),
        json!({"action": "speed", "speed": 3}),
        json!({"action": "speed"}),
        json!({"action": "step", "seconds": 0}),
        json!({"action": "rewind"}),
    ] {
        let refused = control(&app, &admin, &id, body.clone()).await;
        assert_eq!(refused.status, 400, "{body}: {}", refused.text);
        assert_eq!(refused.body["error"]["code"], "validation_failed");
    }
    assert_eq!(state_of(&app, &admin, &id).await.body, before);
    app.stop().await;
}

#[tokio::test]
async fn the_clock_moves_a_playing_replay_at_its_speed() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let start = state_of(&app, &admin, &id).await.body["ts"]
        .as_u64()
        .unwrap();
    control(&app, &admin, &id, json!({"action": "speed", "speed": 10})).await;
    control(&app, &admin, &id, json!({"action": "play"})).await;
    run_clock(&app, 4, Duration::milliseconds(500)).await;
    let moved = state_of(&app, &admin, &id).await.body["ts"]
        .as_u64()
        .unwrap();
    assert_eq!(moved - start, 20_000);
    app.stop().await;
}

#[tokio::test]
async fn opening_another_replay_closes_the_older_and_says_so() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let first = opened(&app, &admin).await;
    let second = open(&app, &admin).await;
    assert_eq!(second.status, 201, "{}", second.text);
    assert_eq!(second.body["closed_replay_id"], first.as_str());
    assert_eq!(state_of(&app, &admin, &first).await.status, 404);
    let id = second.body["replay_id"].as_str().unwrap();
    assert_eq!(state_of(&app, &admin, id).await.status, 200);
    app.stop().await;
}

#[tokio::test]
async fn a_replay_is_its_user_s_alone() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let id = opened(&app, &ann).await;
    let path = format!("{REPLAYS}/{id}");
    for (method, path, body) in [
        (Method::GET, path.clone(), None),
        (Method::DELETE, path.clone(), None),
        (Method::GET, format!("{path}/stream"), None),
        (
            Method::POST,
            format!("{path}/control"),
            Some(json!({"action": "play"})),
        ),
    ] {
        let refused = app.call(method, &path, &admin, body).await;
        assert_eq!(refused.status, 404, "{path}: {}", refused.text);
    }
    assert_eq!(state_of(&app, &ann, &id).await.status, 200);
    app.stop().await;
}

#[tokio::test]
async fn a_closed_replay_is_gone() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let path = format!("{REPLAYS}/{id}");
    let closed = app.call(Method::DELETE, &path, &admin, None).await;
    assert_eq!(closed.status, 204, "{}", closed.text);
    assert_eq!(state_of(&app, &admin, &id).await.status, 404);
    app.stop().await;
}

#[tokio::test]
async fn thirty_idle_minutes_close_a_replay_and_a_read_keeps_it_open() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    run_clock(&app, 1, Duration::minutes(29)).await;
    assert_eq!(state_of(&app, &admin, &id).await.status, 200);
    run_clock(&app, 1, Duration::minutes(29)).await;
    assert_eq!(state_of(&app, &admin, &id).await.status, 200);
    run_clock(&app, 1, Duration::minutes(31)).await;
    tokio::time::timeout(Wait::from_secs(10), async {
        while state_of(&app, &admin, &id).await.status == 200 {
            app.clock.advance(Duration::minutes(31));
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .expect("the idle replay stayed open");
    app.stop().await;
}

#[tokio::test]
async fn a_day_or_underlying_the_archive_lacks_is_not_found_and_a_bad_date_refused() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    for (date, underlying, status) in [
        ("2020-01-01", "NIFTY", 404),
        (DAY, "RELIANCE", 404),
        (DAY, "not a name", 404),
        ("soon", "NIFTY", 400),
    ] {
        let body = json!({"date": date, "underlying": underlying});
        let reply = app.call(Method::POST, REPLAYS, &admin, Some(body)).await;
        assert_eq!(reply.status, status, "{date} {underlying}: {}", reply.text);
    }
    app.stop().await;
}

#[tokio::test]
async fn without_an_archive_a_replay_is_unconfigured() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let reply = open(&app, &admin).await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "unconfigured");
    app.stop().await;
}

#[tokio::test]
async fn a_replay_without_a_strategy_opens_while_the_market_is_open() {
    let app = app_at(FRIDAY_MORNING).await;
    let admin = app.admin().await;
    assert_eq!(open(&app, &admin).await.status, 201);
    app.stop().await;
}

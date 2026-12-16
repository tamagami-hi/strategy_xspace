use super::{REPLAYS, control, listen, until};
use crate::app::{Auth, Reply, TestApp};
use crate::builder::registry_checks_done;
use crate::market_candle_days::{CandleApp, candle_app, candle_archive, candle_root, fixtures};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::market_scan;
use ssp_core::archive::chain::columns::{Column, PriceField, WIRE_ORDER};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::registry::log::LOG_FILE;
use std::path::Path;
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime};

const MINUTE_MS: u64 = 60_000;
const NO_CHAIN: &str = "no chain file for this day";
const IN_THE_SESSION: OffsetDateTime = datetime!(2026-11-02 10:00:00 +05:30);

pub fn day_of(name: &str, date: Date) -> CandleReplayDay {
    let underlying = Underlying::from_name(name).unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    CandleReplayDay::open_index(&candle_root(), underlying, date, &ltp).unwrap()
}

fn archived_frames() -> usize {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = DayColumns::open(
        &fixtures().join("archive"),
        nifty,
        date!(2026 - 10 - 29),
        &WIRE_ORDER,
    );
    day.unwrap().len()
}

pub fn closes_ms(day: &CandleReplayDay) -> Vec<u64> {
    day.seconds().iter().map(|second| second * 1_000).collect()
}

pub async fn open_candles(held: &CandleApp, date: &str, underlying: &str) -> Reply {
    let body = json!({"date": date, "underlying": underlying, "source": "candles"});
    let app = &held.app;
    app.call(Method::POST, REPLAYS, &held.ann, Some(body)).await
}

pub fn id_of(reply: &Reply) -> String {
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["replay_id"].as_str().unwrap().to_string()
}

async fn state_at(app: &TestApp, auth: &Auth, id: &str, ts: u64) -> Value {
    let moved = control(app, auth, id, json!({"action": "seek", "ts": ts})).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    moved.body["state"].clone()
}

#[tokio::test]
async fn a_chain_candle_day_opens_on_its_first_close_with_minutes_as_its_grid() {
    let held = candle_app(Some(&candle_root())).await;
    let oracle = day_of("SENSEX", date!(2024 - 03 - 28));
    let closes = closes_ms(&oracle);
    let reply = open_candles(&held, "2024-03-28", "SENSEX").await;
    let id = id_of(&reply);
    assert_eq!(reply.body["source"], "candles");
    let first = datetime!(2024-03-28 09:16:00 +05:30).unix_timestamp() as u64 * 1_000;
    let last = datetime!(2024-03-28 15:30:00 +05:30).unix_timestamp() as u64 * 1_000;
    let grid =
        json!({"first_ts": first, "last_ts": last, "seconds": 375, "gaps": [], "step_seconds": 60});
    assert_eq!(reply.body["grid"], grid);
    assert_eq!(
        closes
            .windows(2)
            .filter(|pair| pair[1] > pair[0] + 1_000)
            .count(),
        374
    );
    let chain =
        json!({"expiry": oracle.expiry().unwrap().to_string(), "strikes": oracle.strikes()});
    assert_eq!(reply.body["chain"], chain);
    assert_eq!(oracle.strikes().len(), 101);
    let files = json!([
        "1MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst",
        "1MIN/FUTURES/BSE/SENSEX/2024/2024-03-28.bin.zst"
    ]);
    let futures = json!([{"expiry": "2024-04-26", "symbol": "BSE:SENSEX24APRFUT"}]);
    let candles = json!({"files": files, "refused_frames": {}, "no_chain": null, "futures": futures, "no_futures": null});
    assert_eq!(reply.body["candles"], candles);
    let state = held
        .app
        .call(Method::GET, &format!("{REPLAYS}/{id}"), &held.ann, None)
        .await;
    assert_eq!(state.body["ts"], first);
    assert_eq!(state.body["spot_paise"], json!(oracle.spot(0).close()));
    assert_eq!(state.body["vix_x100"], json!(oracle.vix(0).close()));
    assert_eq!(state.body["positions"], json!([]));
    let margin = format!("{REPLAYS}/{id}/margin");
    let margin = held.app.call(Method::GET, &margin, &held.ann, None).await;
    let words = "the SPAN files are not configured, so no margin is worked out";
    assert_eq!(
        margin.body["unknown"],
        json!([{"code": "no_span_files", "words": words}]),
        "{}",
        margin.text
    );
    held.app.stop().await;
}

#[tokio::test]
async fn a_missing_minute_is_the_one_gap_and_the_clock_crosses_it_once() {
    let held = candle_app(Some(&candle_root())).await;
    let closes = closes_ms(&day_of("NIFTY", date!(2026 - 10 - 29)));
    let missing = closes[4] + MINUTE_MS;
    assert_eq!(closes[5], missing + MINUTE_MS);
    let reply = open_candles(&held, "2026-10-29", "NIFTY").await;
    let id = id_of(&reply);
    assert_eq!(reply.body["grid"]["gaps"], json!([[missing, missing]]));
    assert_eq!(reply.body["grid"]["seconds"], 10);
    let heard = listen(&held.app, &held.ann, &id).await;
    until(&heard, "state", 1).await;
    state_at(&held.app, &held.ann, &id, closes[9]).await;
    until(&heard, "end", 1).await;
    let gap = json!({"from_ts": missing, "to_ts": missing});
    assert_eq!(heard.rows("gap", "gaps"), [gap]);
    assert_eq!(heard.named("end")[0], json!({"summary": null}));
    assert!(heard.named("levels").is_empty());
    heard.hang_up();
    held.app.stop().await;
}

#[tokio::test]
async fn the_state_holds_only_the_candles_closed_by_its_second() {
    let held = candle_app(Some(&candle_root())).await;
    let oracle = day_of("NIFTY", date!(2026 - 10 - 29));
    let closes = closes_ms(&oracle);
    let id = id_of(&open_candles(&held, "2026-10-29", "NIFTY").await);
    let (app, ann) = (&held.app, &held.ann);
    let before = state_at(app, ann, &id, closes[1] - 1_000).await;
    assert_eq!(before["spot_paise"], json!(oracle.spot(0).close()));
    assert_eq!(before["vix_x100"], json!(oracle.vix(0).close()));
    let at = state_at(app, ann, &id, closes[1]).await;
    assert_eq!(at["spot_paise"], json!(oracle.spot(1).close()));
    assert_ne!(before["spot_paise"], at["spot_paise"]);
    let stepped = control(app, ann, &id, json!({"action": "step"})).await;
    assert_eq!(stepped.body["state"]["ts"], closes[1] + MINUTE_MS);
    let body = json!({"date": "2026-10-29", "underlying": "NIFTY"});
    let archive = app.call(Method::POST, REPLAYS, ann, Some(body)).await;
    let archived = id_of(&archive);
    let first = archive.body["grid"]["first_ts"].as_u64().unwrap();
    let stepped = control(app, ann, &archived, json!({"action": "step"})).await;
    assert_eq!(stepped.body["state"]["ts"], first + 1_000);
    held.app.stop().await;
}

#[tokio::test]
async fn a_date_both_hold_opens_from_the_source_asked_for() {
    let held = candle_app(Some(&candle_root())).await;
    let (app, ann) = (&held.app, &held.ann);
    for source in [None, Some("archive")] {
        let mut body = json!({"date": "2026-10-29", "underlying": "NIFTY"});
        if let Some(source) = source {
            body["source"] = json!(source);
        }
        let reply = app.call(Method::POST, REPLAYS, ann, Some(body)).await;
        id_of(&reply);
        assert_eq!(
            reply.body["grid"]["seconds"],
            archived_frames(),
            "{source:?}"
        );
        for field in ["source", "candles"] {
            assert!(
                reply.body.get(field).is_none(),
                "{source:?}: {}",
                reply.text
            );
        }
        assert!(
            reply.body["grid"].get("step_seconds").is_none(),
            "{source:?}"
        );
    }
    let candles = open_candles(&held, "2026-10-29", "NIFTY").await;
    id_of(&candles);
    assert_eq!(candles.body["grid"]["seconds"], 10);
    held.app.stop().await;
}

#[tokio::test]
async fn a_spot_only_day_opens_with_its_spot_and_vix_and_says_it_has_no_chain() {
    let held = candle_app(Some(&candle_root())).await;
    let oracle = day_of("NIFTY", date!(2018 - 03 - 01));
    assert!(!oracle.has_chain());
    let reply = open_candles(&held, "2018-03-01", "NIFTY").await;
    let id = id_of(&reply);
    assert_eq!(reply.body["chain"], Value::Null);
    let files = json!([
        "1MIN/INDEX/NSE/NIFTY/2018/2018-03-01.bin.zst",
        "1MIN/INDEX/NSE/INDIAVIX/2018/2018-03-01.bin.zst",
    ]);
    let none = "no futures file for this day: 1MIN/FUTURES/NSE/NIFTY/2018/2018-03-01.bin.zst";
    let candles = json!({"files": files, "refused_frames": {}, "no_chain": NO_CHAIN, "futures": [], "no_futures": none});
    assert_eq!(reply.body["candles"], candles);
    assert_eq!(reply.body["grid"]["seconds"], 30);
    let state = held
        .app
        .call(Method::GET, &format!("{REPLAYS}/{id}"), &held.ann, None)
        .await;
    assert_eq!(state.body["spot_paise"], json!(oracle.spot(0).close()));
    assert_eq!(state.body["vix_x100"], json!(oracle.vix(0).close()));
    assert!(state.body["vix_x100"].is_i64(), "{}", state.text);
    let without = open_candles(&held, "2018-03-02", "NIFTY").await;
    let id = id_of(&without);
    let files = json!(["1MIN/INDEX/NSE/NIFTY/2018/2018-03-02.bin.zst"]);
    assert_eq!(without.body["candles"]["files"], files);
    let state = held
        .app
        .call(Method::GET, &format!("{REPLAYS}/{id}"), &held.ann, None)
        .await;
    assert!(state.body["spot_paise"].is_i64(), "{}", state.text);
    assert_eq!(state.body["vix_x100"], Value::Null);
    held.app.stop().await;
}

#[tokio::test]
async fn a_candle_day_asks_its_strategy_for_candle_settings_and_takes_no_other_source() {
    let held = candle_app(Some(&candle_root())).await;
    let strategy = json!({
        "strategy_id": "01a18e00-0000-7000-8000-000000000002",
        "strategy_version": 1,
        "fill_model": "next_touch",
        "capital_paise": 100_000_000,
    });
    let body = json!({"date": "2024-03-28", "underlying": "SENSEX", "source": "candles", "strategy": strategy});
    let reply = held
        .app
        .call(Method::POST, REPLAYS, &held.ann, Some(body))
        .await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    let paths: Vec<&Value> = reply.body["error"]["details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|detail| &detail["path"])
        .collect();
    assert_eq!(
        paths,
        ["bar_timeframe", "candles.path", "candles.slippage_paise"]
    );
    let body = json!({"date": "2024-03-28", "underlying": "SENSEX", "source": "seconds"});
    let reply = held
        .app
        .call(Method::POST, REPLAYS, &held.ann, Some(body))
        .await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    assert_eq!(reply.body["error"]["details"][0]["path"], "source");
    held.app.stop().await;
}

#[tokio::test]
async fn a_name_or_a_day_the_candle_files_lack_is_not_found() {
    let held = candle_app(Some(&candle_root())).await;
    for (date, underlying) in [
        ("2024-03-28", "NIFTY100"),
        ("2024-03-28", "NIFTY"),
        ("2026-10-29", "NIFTYNXT50"),
    ] {
        let reply = open_candles(&held, date, underlying).await;
        assert_eq!(reply.status, 404, "{underlying} {date}: {}", reply.text);
    }
    held.app.stop().await;
}

#[tokio::test]
async fn without_a_candle_folder_a_candle_day_is_unconfigured() {
    let held = candle_app(None).await;
    let reply = open_candles(&held, "2024-03-28", "SENSEX").await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(reply.body["error"]["message"], "no candle data");
    held.app.stop().await;
}

#[tokio::test]
async fn refused_frames_are_counted_by_kind_and_a_refused_file_fails_as_a_bad_archive_file_does() {
    let broken = fixtures().join("candles/broken");
    let held = candle_app(Some(&broken.join("stamp_repeated"))).await;
    let reply = open_candles(&held, "2026-10-29", "NIFTY").await;
    id_of(&reply);
    assert_eq!(
        reply.body["candles"]["refused_frames"],
        json!({"stamp_repeated": 1})
    );
    assert_eq!(reply.body["grid"]["seconds"], 9);
    held.app.stop().await;
    let held = candle_app(Some(&broken.join("zstd_checksum"))).await;
    let reply = open_candles(&held, "2026-10-29", "NIFTY").await;
    assert_eq!(reply.status, 500, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "internal");
    held.app.stop().await;
}

#[tokio::test]
async fn a_candle_day_opens_before_the_first_registry_check_and_writes_no_registry() {
    let archive = candle_archive();
    let root = candle_root();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", root.to_str()),
    ];
    let app = TestApp::start_held(IN_THE_SESSION, &changes).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    assert_eq!(registry_checks_done(&app).await, 0, "registered already");
    let body = json!({"date": "2026-10-29", "underlying": "NIFTY"});
    let archived = app
        .call(Method::POST, REPLAYS, &ann, Some(body.clone()))
        .await;
    assert_eq!(archived.status, 409, "{}", archived.text);
    let mut candles = body;
    candles["source"] = json!("candles");
    let reply = app.call(Method::POST, REPLAYS, &ann, Some(candles)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let log = market_scan::registry_folder(app.data_path()).join(LOG_FILE);
    assert!(!Path::new(&log).exists(), "{} was written", log.display());
    app.stop().await;
}

use super::REPLAYS;
use crate::app::{Auth, Reply, TestApp};
use crate::archive::{archive_copy, write_day};
use crate::market_data::signed_in;
use crate::store_jobs::settled;
use reqwest::Method;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tempfile::TempDir;
use time::macros::datetime;

const DAY: &str = "2026-10-27";
const EXPIRY: &str = "2026-11-03";
const ONE_MINUTE: &str = "2026-09-01";
const SECOND: u64 = 1_000;
const MINUTE: u64 = 60_000;
const LOW: i64 = 2_450_000;
const HIGH: i64 = 2_455_000;
const NEAR_LOW: i64 = 2_450_400;
const NEAR_HIGH: i64 = 2_454_800;
const VECTORS: usize = 15;
const LTP: usize = 0;
const VOLUME: usize = 2;
const SIDES: [&str; 2] = ["ce", "pe"];

type Quote = (i64, u64);
type Row = (u64, i64, [Quote; 4]);
type Legs = BTreeMap<(i64, &'static str), Vec<Reading>>;

const ROWS: [Row; 8] = [
    (
        0,
        NEAR_LOW,
        [
            (12_000, 2_000),
            (6_000, 1_000),
            (10_000, 1_000),
            (8_000, 500),
        ],
    ),
    (
        59,
        NEAR_LOW,
        [
            (12_100, 2_100),
            (6_100, 1_100),
            (10_100, 1_100),
            (8_100, 600),
        ],
    ),
    (
        60,
        NEAR_LOW,
        [
            (12_200, 2_300),
            (6_200, 1_150),
            (10_200, 1_200),
            (8_200, 650),
        ],
    ),
    (
        119,
        NEAR_HIGH,
        [
            (12_300, 2_400),
            (6_300, 1_300),
            (10_300, 1_400),
            (8_300, 700),
        ],
    ),
    (
        150,
        NEAR_HIGH,
        [
            (12_400, 2_600),
            (6_400, 1_350),
            (10_400, 1_500),
            (8_400, 900),
        ],
    ),
    (
        179,
        NEAR_LOW,
        [
            (12_500, 2_700),
            (6_500, 1_500),
            (10_500, 1_700),
            (8_500, 1_000),
        ],
    ),
    (
        181,
        NEAR_LOW,
        [
            (12_600, 2_800),
            (6_600, 1_600),
            (10_600, 1_800),
            (8_600, 1_100),
        ],
    ),
    (
        245,
        NEAR_HIGH,
        [
            (12_700, 2_900),
            (6_700, 1_700),
            (10_700, 1_900),
            (8_700, 1_200),
        ],
    ),
];

#[derive(Debug, Clone, Copy)]
struct Reading {
    ts: u64,
    ltp: Option<i64>,
    volume: Option<u64>,
}

fn open_ms() -> u64 {
    datetime!(2026-10-27 09:15:00 +05:30).unix_timestamp() as u64 * SECOND
}

fn side_bytes(frame: &mut Vec<u8>, quotes: [Quote; 2]) {
    for vector in 0..VECTORS {
        frame.extend(2u64.to_le_bytes());
        for (ltp, volume) in quotes {
            let value = match vector {
                LTP => ltp,
                VOLUME => volume as i64,
                _ => 1,
            };
            frame.extend(value.to_le_bytes());
        }
    }
}

fn frame_of((at, spot, [low_call, low_put, high_call, high_put]): Row) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend((open_ms() + at * SECOND + 500).to_le_bytes());
    frame.extend(at.to_le_bytes());
    frame.extend(spot.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    side_bytes(&mut frame, [low_call, high_call]);
    frame.extend(2u64.to_le_bytes());
    for strike in [LOW, HIGH] {
        frame.extend(strike.to_le_bytes());
    }
    side_bytes(&mut frame, [low_put, high_put]);
    frame
}

async fn minutes_app() -> (TestApp, Auth, TempDir) {
    let archive = archive_copy();
    let frames: Vec<Vec<u8>> = ROWS.into_iter().map(frame_of).collect();
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day(archive.path(), "NIFTY", DAY, EXPIRY, &frames);
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    settled(&app).await;
    (app, ann, archive)
}

struct Replay<'a> {
    app: &'a TestApp,
    auth: &'a Auth,
    id: String,
    date: &'static str,
}

impl<'a> Replay<'a> {
    async fn opened(app: &'a TestApp, auth: &'a Auth, date: &'static str) -> Self {
        let body = json!({"date": date, "underlying": "NIFTY"});
        let reply = app.call(Method::POST, REPLAYS, auth, Some(body)).await;
        assert_eq!(reply.status, 201, "{}", reply.text);
        let id = reply.body["replay_id"].as_str().unwrap().to_string();
        Self {
            app,
            auth,
            id,
            date,
        }
    }

    async fn series(&self, query: &str) -> Reply {
        let path = format!("{REPLAYS}/{}/series?{query}", self.id);
        self.app.call(Method::GET, &path, self.auth, None).await
    }

    async fn readings(&self, side: &str, strike: i64) -> Vec<Reading> {
        let named = self
            .series(&format!("of={side}&strike_paise={strike}"))
            .await;
        assert_eq!(named.status, 200, "{}", named.text);
        let security = named.body["security_id"].as_u64().unwrap();
        let date = self.date;
        let path =
            format!("/api/v1/market/series?security_id={security}&date={date}&fields=ltp,volume");
        let market = self.app.call(Method::GET, &path, self.auth, None).await;
        assert_eq!(market.status, 200, "{}", market.text);
        let rows = market.body["rows"].as_array().unwrap();
        rows.iter()
            .map(|row| Reading {
                ts: row["ts"].as_u64().unwrap() / SECOND * SECOND,
                ltp: row["ltp"].as_i64().filter(|ltp| *ltp != 0),
                volume: row["volume"].as_u64(),
            })
            .collect()
    }

    async fn legs(&self, strikes: &[i64]) -> Legs {
        let mut legs = BTreeMap::new();
        for strike in strikes {
            for side in SIDES {
                legs.insert((*strike, side), self.readings(side, *strike).await);
            }
        }
        legs
    }
}

fn latest_before(readings: &[Reading], end: u64) -> Option<u64> {
    let before = readings.iter().filter(|each| each.ts < end);
    before.filter_map(|each| each.volume).next_back()
}

fn traded(now: Option<u64>, before: Option<u64>) -> u64 {
    now.zip(before)
        .map_or(0, |(now, before)| now.saturating_sub(before))
}

fn spikes_stamps(priced: &BTreeMap<u64, (i64, i64)>, legs: &Legs) -> Vec<(u64, Option<f64>)> {
    let (mut weighted, mut weight) = (0.0, 0.0);
    let mut marks: BTreeMap<(i64, &str), Option<u64>> = BTreeMap::new();
    let mut stamps = Vec::new();
    for (start, (strike, price)) in priced {
        let end = start + MINUTE;
        let snapshot: BTreeMap<(i64, &str), Option<u64>> = legs
            .iter()
            .map(|(key, readings)| (*key, latest_before(readings, end)))
            .collect();
        let moved = |side: &str| {
            let key = (*strike, side);
            let before = marks.get(&key).copied().flatten();
            traded(snapshot.get(&key).copied().flatten(), before)
        };
        let moved = moved("ce").min(moved("pe"));
        weighted += *price as f64 * moved as f64;
        weight += moved as f64;
        marks = snapshot;
        stamps.push((end, (weight > 0.0).then(|| weighted / weight)));
    }
    stamps
}

fn straddle_minutes(strike: i64, legs: &Legs) -> BTreeMap<u64, (i64, i64)> {
    let mut priced = BTreeMap::new();
    for call in &legs[&(strike, "ce")] {
        let put = legs[&(strike, "pe")].iter().find(|put| put.ts == call.ts);
        if let Some((call_ltp, put_ltp)) = call.ltp.zip(put.and_then(|put| put.ltp)) {
            priced.insert(call.ts / MINUTE * MINUTE, (strike, call_ltp + put_ltp));
        }
    }
    priced
}

fn atm_minutes(atm: &Reply) -> BTreeMap<u64, (i64, i64)> {
    let strikes = atm.body["strike"].as_array().unwrap();
    let mut priced = BTreeMap::new();
    for (at, clock) in clocks(atm).into_iter().enumerate() {
        let price = atm.body["value"][at].as_i64();
        if let Some(both) = strikes[at].as_i64().zip(price) {
            priced.insert(clock / MINUTE * MINUTE, both);
        }
    }
    priced
}

fn by(stamps: &[(u64, Option<f64>)], ts: u64) -> Option<f64> {
    let mut done = stamps.iter().filter(|(end, _)| *end <= ts);
    done.next_back().and_then(|(_, stamp)| *stamp)
}

fn clocks(reply: &Reply) -> Vec<u64> {
    let from = reply.body["from_ts"].as_u64().unwrap();
    let after = reply.body["after"].as_array().unwrap();
    after
        .iter()
        .map(|each| from + each.as_u64().unwrap() * SECOND)
        .collect()
}

fn values(reply: &Reply) -> Vec<Option<f64>> {
    let value = reply.body["value"].as_array().unwrap();
    value.iter().map(Value::as_f64).collect()
}

fn assert_spikes(reply: &Reply, stamps: &[(u64, Option<f64>)], what: &str) {
    assert_eq!(reply.status, 200, "{what}: {}", reply.text);
    for (at, clock) in clocks(reply).into_iter().enumerate() {
        match (values(reply)[at], by(stamps, clock)) {
            (Some(found), Some(expected)) => assert!(
                (found - expected).abs() < 1e-6,
                "{what} at {clock}: {found} against {expected}"
            ),
            (found, expected) => assert_eq!(found, expected, "{what} at {clock}"),
        }
    }
}

#[tokio::test]
async fn a_straddles_vwap_is_spikes_minute_vwap_of_the_market_routes_at_every_width() {
    let (app, auth, _archive) = minutes_app().await;
    let replay = Replay::opened(&app, &auth, DAY).await;
    let legs = replay.legs(&[LOW, HIGH]).await;
    for strike in [LOW, HIGH] {
        let stamps = spikes_stamps(&straddle_minutes(strike, &legs), &legs);
        let plain = replay
            .series(&format!("of=straddle_vwap&strike_paise={strike}"))
            .await;
        assert_spikes(&plain, &stamps, &format!("{strike}"));
        for width in [1, 60, 2] {
            let query = format!("of=straddle_vwap&strike_paise={strike}&width_seconds={width}");
            let cached = replay.series(&query).await;
            assert_eq!(cached.body, plain.body, "{strike} at {width} s");
        }
    }
    let high = replay
        .series(&format!("of=straddle_vwap&strike_paise={HIGH}"))
        .await;
    let worked = (18_600.0 * 100.0 + 19_000.0 * 300.0 + 19_200.0 * 100.0) / 500.0;
    assert_eq!(values(&high).last().copied().flatten(), Some(worked));
    app.stop().await;
}

#[tokio::test]
async fn the_atm_straddles_vwap_carries_one_total_across_its_strike_changes() {
    let (app, auth, _archive) = minutes_app().await;
    let replay = Replay::opened(&app, &auth, DAY).await;
    let legs = replay.legs(&[LOW, HIGH]).await;
    let atm = replay.series("of=atm_straddle").await;
    let stamps = spikes_stamps(&atm_minutes(&atm), &legs);
    let vwap = replay.series("of=atm_straddle_vwap&width_seconds=60").await;
    assert_spikes(&vwap, &stamps, "the ATM straddle");
    assert_eq!(vwap.body["after"], atm.body["after"]);
    let plain = replay.series("of=atm_straddle_vwap").await;
    assert_eq!(plain.body, vwap.body);
    let worked = (18_600.0 * 100.0 + 19_000.0 * 200.0 + 19_200.0 * 100.0) / 400.0;
    assert_eq!(values(&vwap).last().copied().flatten(), Some(worked));
    app.stop().await;
}

#[tokio::test]
async fn a_straddles_vwap_asks_for_a_strike_and_a_days_one_minute_weighs_nothing() {
    let (app, auth) = signed_in().await;
    let replay = Replay::opened(&app, &auth, ONE_MINUTE).await;
    for query in [
        "of=straddle_vwap&width_seconds=60",
        "of=straddle_vwap&strike_paise=1",
    ] {
        let reply = replay.series(query).await;
        assert_eq!(reply.status, 400, "{query}: {}", reply.text);
        assert_eq!(reply.body["error"]["details"][0]["path"], "strike_paise");
    }
    let atm = replay.series("of=atm_straddle_vwap").await;
    assert_eq!(atm.status, 200, "{}", atm.text);
    assert!(values(&atm).iter().all(Option::is_none), "{}", atm.text);
    app.stop().await;
}

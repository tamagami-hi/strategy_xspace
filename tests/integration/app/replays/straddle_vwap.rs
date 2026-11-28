use super::REPLAYS;
use crate::app::{Auth, Reply, TestApp};
use crate::market_data::signed_in;
use reqwest::Method;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const EXPIRY_DAY: &str = "2026-09-01";
const SECOND: u64 = 1_000;
const QUARTER: u64 = 900_000;
const WIDTHS: [u64; 3] = [1, 5, 60];
const FALLS: i64 = 2_465_000;
const ELEVEN: u64 = 11_000;

#[derive(Debug, Clone, Copy)]
struct Reading {
    ts: u64,
    ltp: Option<i64>,
    volume: Option<u64>,
}

#[derive(Debug, Clone, Copy)]
struct Asked {
    origin: u64,
    width: u64,
    clock: u64,
}

impl Asked {
    fn start(self, ts: u64) -> u64 {
        if self.width == 1 {
            return ts;
        }
        let span = self.width * SECOND;
        self.origin + (ts - SECOND - self.origin) / span * span
    }

    fn starts(self, readings: &[(u64, u64)]) -> Vec<u64> {
        let mut starts: Vec<u64> = readings.iter().map(|(ts, _)| self.start(*ts)).collect();
        starts.dedup();
        starts
    }
}

async fn opened(app: &TestApp, auth: &Auth) -> Value {
    let body = json!({"date": EXPIRY_DAY, "underlying": "NIFTY"});
    let reply = app.call(Method::POST, REPLAYS, auth, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body
}

async fn series(app: &TestApp, auth: &Auth, id: &str, query: &str) -> Reply {
    let path = format!("{REPLAYS}/{id}/series?{query}");
    app.call(Method::GET, &path, auth, None).await
}

async fn readings(app: &TestApp, auth: &Auth, id: &str, side: &str, strike: i64) -> Vec<Reading> {
    let named = series(app, auth, id, &format!("of={side}&strike_paise={strike}")).await;
    assert_eq!(named.status, 200, "{}", named.text);
    let security = named.body["security_id"].as_u64().unwrap();
    let path =
        format!("/api/v1/market/series?security_id={security}&date={EXPIRY_DAY}&fields=ltp,volume");
    let market = app.call(Method::GET, &path, auth, None).await;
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

fn bar_volumes(seen: &[Reading], asked: Asked) -> Vec<(u64, Option<u64>)> {
    let at_open = seen.iter().filter(|each| each.ts <= asked.origin);
    let mut before = at_open.filter_map(|each| each.volume).next_back();
    let later: Vec<(u64, u64)> = seen
        .iter()
        .filter(|each| each.ts > asked.origin)
        .filter_map(|each| Some((each.ts, each.volume?)))
        .collect();
    let mut volumes = Vec::new();
    for start in asked.starts(&later) {
        let inside: Vec<u64> = later
            .iter()
            .filter(|(ts, _)| asked.start(*ts) == start)
            .map(|(_, volume)| *volume)
            .collect();
        let walked: Vec<u64> = before.iter().chain(&inside).copied().collect();
        let fell = walked.windows(2).any(|pair| pair[1] < pair[0]);
        let last = *inside.last().unwrap();
        let volume = before.filter(|_| !fell).map(|base| last - base);
        volumes.push((start, volume));
        before = Some(last);
    }
    volumes
}

fn leg_vwap(readings: &[Reading], asked: Asked) -> Option<f64> {
    let seen: Vec<Reading> = readings
        .iter()
        .copied()
        .filter(|each| each.ts <= asked.clock)
        .collect();
    let volumes = bar_volumes(&seen, asked);
    let priced: Vec<(u64, u64)> = seen
        .iter()
        .filter(|each| asked.width == 1 || each.ts > asked.origin)
        .filter_map(|each| Some((each.ts, each.ltp? as u64)))
        .collect();
    let (mut weighted, mut traded, mut value) = (0.0, 0, None);
    for start in asked.starts(&priced) {
        let prices: Vec<u64> = priced
            .iter()
            .filter(|(ts, _)| asked.start(*ts) == start)
            .map(|(_, price)| *price)
            .collect();
        let end = if asked.width == 1 {
            start
        } else {
            start + asked.width * SECOND
        };
        if end <= asked.origin {
            value = None;
            continue;
        }
        let high = *prices.iter().max().unwrap();
        let low = *prices.iter().min().unwrap();
        let typical = (high + low + prices.last().unwrap()) as f64 / 3.0;
        let volume = volumes
            .iter()
            .find(|(at, _)| *at == start)
            .and_then(|(_, volume)| *volume);
        let volume = volume?;
        weighted += typical * volume as f64;
        traded += volume;
        value = (traded > 0).then(|| weighted / traded as f64);
    }
    value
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

fn assert_near(found: Option<f64>, expected: Option<f64>, what: &str) {
    match (found, expected) {
        (Some(found), Some(expected)) => {
            assert!(
                (found - expected).abs() < 1e-6,
                "{what}: {found} against {expected}"
            );
        }
        _ => assert_eq!(found, expected, "{what}"),
    }
}

#[tokio::test]
async fn a_straddles_vwap_is_the_ce_vwap_plus_the_pe_vwap_from_the_market_routes() {
    let (app, auth) = signed_in().await;
    let replay = opened(&app, &auth).await;
    let id = replay["replay_id"].as_str().unwrap();
    let first = replay["grid"]["first_ts"].as_u64().unwrap();
    let origin = first / QUARTER * QUARTER;
    let strikes = replay["chain"]["strikes"].as_array().unwrap();
    let middle = strikes[strikes.len() / 2].as_i64().unwrap();
    for strike in [middle, FALLS] {
        let call = readings(&app, &auth, id, "ce", strike).await;
        let put = readings(&app, &auth, id, "pe", strike).await;
        for width in WIDTHS {
            let query = format!("of=straddle_vwap&strike_paise={strike}&width_seconds={width}");
            let reply = series(&app, &auth, id, &query).await;
            assert_eq!(reply.status, 200, "{}", reply.text);
            let found = values(&reply);
            assert_eq!(found.len(), clocks(&reply).len());
            for (at, clock) in clocks(&reply).into_iter().enumerate() {
                let asked = Asked {
                    origin,
                    width,
                    clock,
                };
                let expected = leg_vwap(&call, asked)
                    .zip(leg_vwap(&put, asked))
                    .map(|(call, put)| call + put);
                assert_near(
                    found[at],
                    expected,
                    &format!("{strike} at {width} s, {clock}"),
                );
            }
            assert!(
                found.iter().flatten().count() > 3,
                "{strike} at {width} s: {found:?}"
            );
            let eleventh = clocks(&reply)
                .iter()
                .position(|clock| *clock == first + ELEVEN);
            let fell = found[eleventh.unwrap()].is_none();
            assert_eq!(fell, strike == FALLS, "{strike} at {width} s: {found:?}");
        }
    }
    app.stop().await;
}

#[tokio::test]
async fn the_atm_straddles_vwap_is_the_straddles_at_each_frames_atm_strike() {
    let (app, auth) = signed_in().await;
    let replay = opened(&app, &auth).await;
    let id = replay["replay_id"].as_str().unwrap();
    let price = series(&app, &auth, id, "of=atm_straddle").await;
    let named: Vec<Option<i64>> = price.body["strike"]
        .as_array()
        .unwrap()
        .iter()
        .map(Value::as_i64)
        .collect();
    let held: BTreeSet<i64> = named.iter().flatten().copied().collect();
    assert!(
        held.len() > 1,
        "the ATM strike moves on the fixture day: {named:?}"
    );
    for width in WIDTHS {
        let query = format!("of=atm_straddle_vwap&width_seconds={width}");
        let atm = series(&app, &auth, id, &query).await;
        assert_eq!(atm.status, 200, "{}", atm.text);
        assert_eq!(atm.body["after"], price.body["after"]);
        let atm = values(&atm);
        assert!(atm.iter().flatten().count() > 3, "{width} s: {atm:?}");
        for strike in &held {
            let query = format!("of=straddle_vwap&strike_paise={strike}&width_seconds={width}");
            let straddle = values(&series(&app, &auth, id, &query).await);
            for (at, _) in named
                .iter()
                .enumerate()
                .filter(|(_, each)| **each == Some(*strike))
            {
                assert_near(
                    atm[at],
                    straddle[at],
                    &format!("{strike} at {width} s, frame {at}"),
                );
            }
        }
        for (at, _) in named.iter().enumerate().filter(|(_, each)| each.is_none()) {
            assert_eq!(atm[at], None, "frame {at} has no spot");
        }
    }
    app.stop().await;
}

#[tokio::test]
async fn a_straddles_vwap_asks_for_a_strike_of_the_day_and_a_charts_width() {
    let (app, auth) = signed_in().await;
    let replay = opened(&app, &auth).await;
    let id = replay["replay_id"].as_str().unwrap();
    let strike = replay["chain"]["strikes"][0].as_i64().unwrap();
    for (query, path) in [
        (
            "of=straddle_vwap&width_seconds=60".to_string(),
            "strike_paise",
        ),
        (
            "of=straddle_vwap&strike_paise=1&width_seconds=60".to_string(),
            "strike_paise",
        ),
        (
            format!("of=straddle_vwap&strike_paise={strike}"),
            "width_seconds",
        ),
        (
            format!("of=straddle_vwap&strike_paise={strike}&width_seconds=2"),
            "width_seconds",
        ),
        ("of=atm_straddle_vwap".to_string(), "width_seconds"),
        (
            "of=atm_straddle_vwap&width_seconds=0".to_string(),
            "width_seconds",
        ),
    ] {
        let reply = series(&app, &auth, id, &query).await;
        assert_eq!(reply.status, 400, "{query}: {}", reply.text);
        assert_eq!(reply.body["error"]["details"][0]["path"], path, "{query}");
    }
    app.stop().await;
}

use super::as_a_run::{Setup, ended_as_its_run};
use super::scans_seen;
use crate::app::TestApp;
use crate::archive::write_day;
use crate::limits::support::{Work, finished, work};
use crate::runs::{post_run, run_body};
use crate::strategy::{create, edited};
use crate::walk_forward_held::finished_run;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::clock::unix_second;
use tempfile::TempDir;
use time::Date;
use time::macros::{date, time};
use uuid::Uuid;

const EARLIER: Date = date!(2026 - 10 - 19);
const DAY: Date = date!(2026 - 10 - 20);
const THURSDAY: Date = date!(2026 - 10 - 15);
const LEFT_OUT: Date = date!(2026 - 10 - 16);
const EXPIRY: &str = "2026-10-27";
const EVERY: u64 = 30;
const SESSION_SECONDS: u64 = 23_100;
const STRIKES: [i64; 9] = [
    2_480_000, 2_485_000, 2_490_000, 2_495_000, 2_500_000, 2_505_000, 2_510_000, 2_515_000,
    2_520_000,
];
const JUMP_FROM: u64 = 4_500;
const JUMP_SECONDS: u64 = 60;
const JUMP_PAISE: f64 = 25_000.0;

fn spot_at(since_open: u64, jumps: bool) -> i64 {
    let wave = 3_000.0 * (since_open as f64 / 600.0).sin();
    let wiggle = 150.0 * ((since_open / EVERY) as f64 * 1.7).sin();
    let jump = match jumps {
        true => {
            JUMP_PAISE
                * ((since_open.saturating_sub(JUMP_FROM)) as f64 / JUMP_SECONDS as f64).min(1.0)
        }
        false => 0.0,
    };
    (2_500_000.0 + wave + wiggle + jump).round() as i64
}

fn premium(spot: i64, strike: i64, call: bool) -> i64 {
    let intrinsic = if call { spot - strike } else { strike - spot };
    intrinsic.max(0) + 9_000
}

fn frame(timestamp_ms: u64, spot: i64, traded: u64) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(timestamp_ms.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(spot.to_le_bytes());
    frame.extend(1_500i64.to_le_bytes());
    for call in [true, false] {
        for vector in 0..15 {
            frame.extend((STRIKES.len() as u64).to_le_bytes());
            for strike in STRIKES {
                let ltp = premium(spot, strike, call);
                let value = match vector {
                    0 => ltp,
                    1 => 4_000,
                    2 => 900 + traded as i64,
                    5 => ltp - 10,
                    6 | 8 => 1_800,
                    7 => ltp + 10,
                    _ => 0,
                };
                frame.extend(value.to_le_bytes());
            }
        }
        if call {
            frame.extend((STRIKES.len() as u64).to_le_bytes());
            for strike in STRIKES {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

fn write_session(root: &std::path::Path, date: Date, jumps: bool) {
    write_index(root, "NIFTY", date, jumps);
}

fn write_index(root: &std::path::Path, index: &str, date: Date, jumps: bool) {
    let open = unix_second(date, time!(09:15));
    let frames: Vec<Vec<u8>> = (0..SESSION_SECONDS / EVERY)
        .map(|step| {
            let since = step * EVERY;
            frame((open + since) * 1_000 + 200, spot_at(since, jumps), step)
        })
        .collect();
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day(root, index, &date.to_string(), EXPIRY, &frames);
}

async fn spiking() -> (crate::limits::support::Ready, TempDir) {
    let archive = tempfile::tempdir().unwrap();
    write_session(archive.path(), EARLIER, false);
    write_session(archive.path(), DAY, true);
    let root = archive.path().to_str().unwrap();
    let work = work(TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await).await;
    let day = DAY.to_string();
    let body = run_body(work.strategy, &day, &day);
    (finished(work, body).await, archive)
}

async fn on_a_spike(work: &Work, expr: &str) -> Uuid {
    let spec = edited(|spec: &mut Value| {
        spec["timing"]["entry"] = json!({"between": ["09:20:00", "14:20:00"]});
        spec["timing"]["no_reentry_after"] = Value::Null;
        spec["entry"] = json!({"type": "condition", "expr": expr, "max_entries": 1});
    });
    let made = create(&work.app, &work.owner, "on a spike", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

#[tokio::test]
async fn a_spike_entry_gives_its_run_s_fills_in_a_replay_of_the_day() {
    let (ready, _archive) = spiking().await;
    let strategy = on_a_spike(&ready.work, r#"spike("spot", 10m, 1, 15m).up > 8"#).await;
    let setup = Setup {
        model: "next_touch",
        delay: Value::Null,
        plan: Value::Null,
    };
    let ended = ended_as_its_run(&ready, strategy, &DAY.to_string(), &setup).await;
    let entry = ended
        .fills
        .first()
        .unwrap_or_else(|| panic!("no entry: {}", ended.end));
    let jumped = unix_second(DAY, time!(09:15)) + JUMP_FROM;
    let at = entry[0].as_i64().unwrap() as u64 / 1_000;
    assert!(
        (jumped..jumped + JUMP_SECONDS + 2 * EVERY).contains(&at),
        "{entry}"
    );
    ready.work.app.stop().await;
}

async fn fills_on(work: &Work, strategy: Uuid, from: Date) -> Vec<Value> {
    let (from, day) = (from.to_string(), DAY.to_string());
    let posted = post_run(&work.app, &work.owner, run_body(strategy, &from, &day)).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    finished_run(work, run).await;
    let path = format!("/api/v1/runs/{run}/fills?limit=500");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    let items = reply.body["items"].as_array().cloned();
    let opened = unix_second(DAY, time!(00:00)) as i64 * 1_000;
    let on_day = items
        .unwrap_or_else(|| panic!("{}", reply.text))
        .into_iter();
    let on_day = on_day.filter(|fill| fill["ts"].as_i64().is_some_and(|ts| ts >= opened));
    on_day
        .map(|fill| {
            json!([
                fill["ts"],
                fill["leg"],
                fill["side"],
                fill["fill_price_paise"]
            ])
        })
        .collect()
}

#[tokio::test]
async fn spike_starts_afresh_after_a_left_out_day_as_a_run_starting_there_does() {
    let archive = tempfile::tempdir().unwrap();
    write_session(archive.path(), THURSDAY, false);
    write_index(archive.path(), "BANKNIFTY", LEFT_OUT, false);
    write_session(archive.path(), DAY, true);
    let root = archive.path().to_str().unwrap();
    let work = work(TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await).await;
    scans_seen(&work.app).await;
    let strategy = on_a_spike(&work, r#"spike("spot", 10m, 1, 15m).up > 8"#).await;
    let across = fills_on(&work, strategy, THURSDAY).await;
    let alone = fills_on(&work, strategy, DAY).await;
    assert!(!alone.is_empty());
    assert_eq!(across, alone);
    work.app.stop().await;
}

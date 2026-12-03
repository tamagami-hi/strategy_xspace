use super::attached::{attached_on, post, seek, wait_for};
use super::{listen, registered};
use crate::app::TestApp;
use crate::limits::support::{Work, work};
use crate::runs::{post_run, run_body};
use crate::strategy::{create, edited};
use crate::walk_forward_held::finished_run;
use reqwest::Method;
use serde_json::{Value, json};
use std::path::Path;
use uuid::Uuid;

const TUESDAY: &str = "2026-10-27";
const AFTER_UNTRUSTED: &str = "2026-09-01";

fn drawn_the_day_before() -> Value {
    edited(|spec| {
        spec["timing"]["entry"] = json!({"between": ["09:20:00", "12:00:00"]});
        spec["entry"] = json!({
            "type": "range_breakout", "kind": "btst", "source": "spot",
            "range_start": "09:15:00", "range_end": "09:30:00", "breakout": "either",
            "buffer": {"type": "points", "value_paise": 500},
            "on_high": {"open": ["ce_short"]}, "on_low": {"open": ["pe_short"]},
            "stop_loss_at_range": null, "check_on": {"type": "ltp"},
        });
    })
}

fn drawn_in_the_first_seconds() -> Value {
    edited(|spec| {
        spec["timing"]["entry"] = json!({"between": ["09:15:12", "09:15:16"]});
        spec["timing"]["no_reentry_after"] = Value::Null;
        spec["entry"] = json!({
            "type": "range_breakout", "kind": "btst", "source": "spot",
            "range_start": "09:15:00", "range_end": "09:15:10", "breakout": "either",
            "buffer": {"type": "points", "value_paise": 500},
            "on_high": {"open": ["ce_short"]}, "on_low": {"open": ["pe_short"]},
            "stop_loss_at_range": null, "check_on": {"type": "ltp"},
        });
    })
}

async fn run_unknown(work: &Work, strategy: Uuid, untrusted: bool) -> bool {
    let mut body = run_body(strategy, AFTER_UNTRUSTED, AFTER_UNTRUSTED);
    body["include_untrusted_days"] = json!(untrusted);
    let posted = post_run(&work.app, &work.owner, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    finished_run(work, run).await;
    let path = format!("/api/v1/runs/{run}/events");
    let events = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(events.status, 200, "{}", events.text);
    events.text.contains("range_unknown")
}

async fn replay_unknown(work: &Work, strategy: Uuid, untrusted: bool) -> bool {
    let mut asked = attached_on(strategy, AFTER_UNTRUSTED);
    asked["strategy"]["include_untrusted_days"] = json!(untrusted);
    let reply = post(&work.app, &work.owner, asked).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let heard = listen(&work.app, &work.owner, &id).await;
    seek(work, &id, reply.body["grid"]["last_ts"].as_u64().unwrap()).await;
    wait_for(&heard, "end").await;
    heard.hang_up();
    let events = heard.rows("event", "events");
    events.iter().any(|event| event["kind"] == "range_unknown")
}

async fn unknown_in_run_and_replay(untrusted: bool) -> (bool, bool) {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let root = archive.to_str().unwrap();
    let work = work(TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await).await;
    registered(&work.app).await;
    let made = create(
        &work.app,
        &work.owner,
        "drawn",
        drawn_in_the_first_seconds(),
    )
    .await;
    assert_eq!(made.status, 201, "{}", made.text);
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let ran = run_unknown(&work, strategy, untrusted).await;
    let replayed = replay_unknown(&work, strategy, untrusted).await;
    work.app.stop().await;
    (ran, replayed)
}

async fn range_unknown_on_tuesday(case: &str) -> bool {
    let holds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples/holds");
    let archive = holds.join(case);
    let root = archive.to_str().unwrap();
    let work = work(TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await).await;
    registered(&work.app).await;
    let made = create(&work.app, &work.owner, "drawn", drawn_the_day_before()).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let reply = post(&work.app, &work.owner, attached_on(strategy, TUESDAY)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let heard = listen(&work.app, &work.owner, &id).await;
    seek(&work, &id, reply.body["grid"]["last_ts"].as_u64().unwrap()).await;
    wait_for(&heard, "end").await;
    heard.hang_up();
    let events = heard.named("event");
    work.app.stop().await;
    events.iter().any(|event| event["kind"] == "range_unknown")
}

#[tokio::test]
async fn a_replay_s_prior_range_is_unknown_when_the_archive_s_day_before_is_a_gap() {
    assert!(range_unknown_on_tuesday("missing").await);
    assert!(!range_unknown_on_tuesday("steady").await);
}

#[tokio::test]
async fn a_replay_reads_an_untrusted_window_day_as_its_run_does() {
    assert_eq!(unknown_in_run_and_replay(true).await, (false, false));
    assert_eq!(unknown_in_run_and_replay(false).await, (true, true));
}

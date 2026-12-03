use super::attached::{attached_on, post, seek, wait_for};
use super::{listen, registered};
use crate::app::TestApp;
use crate::limits::support::work;
use crate::strategy::{create, edited};
use serde_json::{Value, json};
use std::path::Path;
use uuid::Uuid;

const TUESDAY: &str = "2026-10-27";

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

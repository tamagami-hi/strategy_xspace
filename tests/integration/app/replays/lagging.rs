use super::attached::{seek, wait_for};
use super::levels::{Merged, ms, opened, trailed};
use super::{control, listen, until, until_at};
use crate::app::TestApp;
use crate::limits::support::{Work, archived};
use serde_json::json;
use std::time::Duration as Wait;
use time::Duration;
use time::macros::datetime;
use uuid::Uuid;

const PUBLISHES_UNHEARD: usize = 400;
const PUBLISH_EVERY: Duration = Duration::milliseconds(334);
const A_MINUTE_A_PUBLISH: Duration = Duration::seconds(1);
const A_POLL_AND_MORE: Wait = Wait::from_millis(12);

fn played_while_the_runtime_is_starved(app: &TestApp, each: Duration) {
    for _ in 0..PUBLISHES_UNHEARD {
        app.clock.advance(each);
        std::thread::sleep(A_POLL_AND_MORE);
    }
}

async fn fresh_at(work: &Work, strategy: Uuid, ts: u64) -> Merged {
    let (fresh_id, _) = opened(work, strategy).await;
    seek(work, &fresh_id, ts).await;
    let fresh = listen(&work.app, &work.owner, &fresh_id).await;
    until(&fresh, "levels", 1).await;
    let whole = Merged::of(&fresh.named("levels"));
    fresh.hang_up();
    assert!(!whole.steps_of("leg:0:stop").is_empty(), "{whole:?}");
    whole
}

#[tokio::test]
async fn a_listener_left_behind_past_the_channel_ends_holding_a_fresh_replay_s_levels() {
    let work = archived().await;
    let strategy = trailed(&work).await;
    let (id, _) = opened(&work, strategy).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    until(&heard, "levels", 1).await;
    seek(&work, &id, ms(datetime!(2026-10-26 09:20:00 +05:30))).await;
    until(&heard, "levels", 2).await;
    let play = json!({"action": "play"});
    let played = control(&work.app, &work.owner, &id, play).await;
    assert_eq!(played.status, 200, "{}", played.text);
    played_while_the_runtime_is_starved(&work.app, PUBLISH_EVERY);
    let pause = json!({"action": "pause"});
    control(&work.app, &work.owner, &id, pause).await;
    let target = ms(datetime!(2026-10-26 12:30:00 +05:30));
    seek(&work, &id, target).await;
    until_at(&heard, target).await;
    assert!(heard.missed() > 0, "{:?}", heard.named("history"));
    let behind = Merged::of(&heard.named("levels"));
    heard.hang_up();
    let whole = fresh_at(&work, strategy, target).await;
    assert_eq!(behind.steps_of("leg:0:stop"), whole.steps_of("leg:0:stop"));
    assert_eq!(behind, whole);
    work.app.stop().await;
}

#[tokio::test]
async fn a_listener_left_behind_as_the_day_ends_holds_what_a_new_listener_is_sent() {
    let work = archived().await;
    let strategy = trailed(&work).await;
    let (id, grid) = opened(&work, strategy).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    until(&heard, "levels", 1).await;
    seek(&work, &id, ms(datetime!(2026-10-26 09:20:00 +05:30))).await;
    until(&heard, "levels", 2).await;
    let speed = json!({"action": "speed", "speed": 60});
    control(&work.app, &work.owner, &id, speed).await;
    let played = control(&work.app, &work.owner, &id, json!({"action": "play"})).await;
    assert_eq!(played.status, 200, "{}", played.text);
    played_while_the_runtime_is_starved(&work.app, A_MINUTE_A_PUBLISH);
    let end = wait_for(&heard, "end").await;
    assert!(end["summary"].is_object(), "{end}");
    let last = grid["last_ts"].as_u64().unwrap();
    until_at(&heard, last).await;
    assert!(heard.missed() > 0, "{:?}", heard.named("history"));
    let behind = Merged::of(&heard.named("levels"));
    let fresh = listen(&work.app, &work.owner, &id).await;
    until(&fresh, "history", 1).await;
    assert_eq!(wait_for(&fresh, "end").await, end);
    for (name, listed) in [("fill", "fills"), ("event", "events"), ("gap", "gaps")] {
        assert_eq!(heard.rows(name, listed), fresh.rows(name, listed), "{name}");
    }
    assert!(!fresh.rows("fill", "fills").is_empty());
    let sent = ["fill", "event", "gap"].map(|name| heard.named(name).len());
    let kept = [("fill", "fills"), ("event", "events"), ("gap", "gaps")];
    let restored = kept.map(|(name, listed)| heard.rows(name, listed).len());
    assert!(
        sent.iter().sum::<usize>() < restored.iter().sum(),
        "{sent:?} {restored:?}"
    );
    fresh.hang_up();
    heard.hang_up();
    assert_eq!(behind, fresh_at(&work, strategy, last).await);
    work.app.stop().await;
}

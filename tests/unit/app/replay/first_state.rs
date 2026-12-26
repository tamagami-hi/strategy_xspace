use super::*;
use crate::replay::history::SharedHistory;
use serde_json::json;
use ssp_core::archive::layout::Underlying;
use std::time::Duration;

const SOON: Duration = Duration::from_millis(50);
const LONG: Duration = Duration::from_secs(5);

fn handle_with(state: watch::Receiver<Value>) -> Handle {
    let (commands, _) = mpsc::channel();
    let (events, _) = broadcast::channel(1);
    Handle {
        id: Uuid::now_v7(),
        owner: Uuid::now_v7(),
        watched: Watched::Index(Underlying::from_name("NIFTY").unwrap()),
        first_second: 0,
        day: HeldDay::Chain(Weak::new()),
        commands,
        state,
        events,
        levels: SharedLevels::default(),
        history: SharedHistory::default(),
        quotes_kept: AtomicBool::new(false),
        what_if: Arc::default(),
    }
}

#[tokio::test]
async fn a_state_read_before_the_replay_publishes_waits_for_its_first_one() {
    let (sender, state) = watch::channel(Value::Null);
    let handle = handle_with(state);
    let first = json!({"ts": 1_000});
    let sent = first.clone();
    let publishing = tokio::spawn(async move {
        tokio::time::sleep(SOON).await;
        sender.send_replace(sent);
        sender
    });
    let read = tokio::time::timeout(LONG, handle.state()).await;
    assert_eq!(read.unwrap(), Ok(first));
    drop(publishing.await);
}

#[tokio::test]
async fn a_replay_that_ends_before_its_first_state_answers_closed() {
    let (sender, state) = watch::channel(Value::Null);
    let handle = handle_with(state);
    drop(sender);
    assert_eq!(handle.state().await, Err(ControlError::Closed));
}

#[tokio::test]
async fn a_state_already_published_is_answered_at_once() {
    let (sender, state) = watch::channel(Value::Null);
    let handle = handle_with(state);
    sender.send_replace(json!({"ts": 2_000}));
    assert_eq!(handle.state().await, Ok(json!({"ts": 2_000})));
}

#[test]
fn a_replay_is_closed_once_its_session_is_gone() {
    let (sender, state) = watch::channel(Value::Null);
    let handle = handle_with(state);
    assert!(!handle.is_closed());
    drop(sender);
    assert!(handle.is_closed());
}

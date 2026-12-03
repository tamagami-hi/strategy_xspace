use super::attached::{attached_on, post, seek, wait_for};
use super::listen;
use crate::limits::support::ready;
use serde_json::Value;

const DAY: &str = "2026-10-26";

fn rows(state: &Value) -> &Vec<Value> {
    state["closed"].as_array().unwrap()
}

fn sum(trades: &[Value]) -> i64 {
    trades
        .iter()
        .map(|trade| trade["pnl_paise"].as_i64().unwrap())
        .sum()
}

#[tokio::test]
async fn a_trade_stays_in_the_state_once_closed_and_leaves_it_on_a_seek_before_its_exit() {
    let ready = ready().await;
    let work = &ready.work;
    let reply = post(&work.app, &work.owner, attached_on(work.strategy, DAY)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let first = reply.body["grid"]["first_ts"].as_u64().unwrap();
    let last = reply.body["grid"]["last_ts"].as_u64().unwrap();
    let heard = listen(&work.app, &work.owner, &id).await;
    let start = seek(work, &id, first).await;
    assert!(rows(&start).is_empty(), "{start}");
    let held = seek(work, &id, last - 1_000).await;
    let trades = rows(&held).clone();
    assert!(!trades.is_empty(), "{held}");
    assert_eq!(
        sum(&trades),
        held["pnl"]["realised_paise"].as_i64().unwrap()
    );
    for trade in &trades {
        let (entry, exit) = (trade["entry_ts"].as_i64(), trade["exit_ts"].as_i64());
        assert!(entry.unwrap() < exit.unwrap(), "{trade}");
        assert!(trade["entry_paise"].is_i64() && trade["exit_paise"].is_i64());
        assert!(
            trade["reason"].is_string() && trade["qty"].is_i64(),
            "{trade}"
        );
    }
    let earliest = trades
        .iter()
        .map(|trade| trade["exit_ts"].as_u64().unwrap());
    let before = seek(work, &id, earliest.min().unwrap() - 1_000).await;
    assert!(rows(&before).is_empty(), "{before}");
    let ended = seek(work, &id, last).await;
    let end = wait_for(&heard, "end").await;
    let gross = end["summary"]["gross_pnl"]["value"].as_i64().unwrap();
    assert_eq!(sum(rows(&ended)), gross, "{ended}");
    let event = heard.rows("event", "events").into_iter().next().unwrap();
    assert!(
        event.get("leg").is_some() && event.get("security_id").is_some(),
        "{event}"
    );
    heard.hang_up();
    ready.work.app.stop().await;
}

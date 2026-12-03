use super::{Heard, REPLAYS, control, listen, registered, state_after};
use crate::app::{Auth, Reply, TestApp};
use crate::limits::support::{Ready, Work, ready};
use crate::strategy::{create, edited};
use crate::sweeps::held;
use reqwest::Method;
use serde_json::{Value, json};
use std::time::Duration as Wait;
use uuid::Uuid;

const DAY: &str = "2026-10-26";

fn attached(strategy: Uuid) -> Value {
    attached_on(strategy, DAY)
}

pub(super) fn attached_on(strategy: Uuid, day: &str) -> Value {
    json!({
        "date": day, "underlying": "NIFTY",
        "strategy": {
            "strategy_id": strategy, "strategy_version": 1,
            "fill_model": "next_touch", "capital_paise": 50_000_000,
        },
    })
}

pub(super) async fn post(app: &TestApp, auth: &Auth, body: Value) -> Reply {
    app.call(Method::POST, REPLAYS, auth, Some(body)).await
}

async fn opened(work: &Work) -> (String, Value) {
    let reply = post(&work.app, &work.owner, attached(work.strategy)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    (id, reply.body["grid"].clone())
}

pub(super) async fn seek(work: &Work, id: &str, ts: u64) -> Value {
    let body = json!({"action": "seek", "ts": ts});
    let reply = control(&work.app, &work.owner, id, body).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["state"].clone()
}

async fn day_net(ready: &Ready) -> i64 {
    let work = &ready.work;
    let path = format!("/api/v1/runs/{}/daily?adjustment=base", ready.run);
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    let days = reply.body["days"].as_array().unwrap();
    let day = days.iter().find(|day| day["date"] == DAY).unwrap();
    day["net_pnl_paise"]
        .as_i64()
        .unwrap_or_else(|| panic!("{day}"))
}

#[tokio::test]
async fn with_the_hold_on_a_replay_with_a_strategy_is_refused_while_the_market_is_open() {
    let held = held().await;
    crate::hold::switch_hold(&held.app.pool, false).await;
    registered(&held.app).await;
    crate::hold::switch_hold(&held.app.pool, true).await;
    let reply = post(&held.app, &held.ann, attached(held.strategy)).await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "market_open", "{}", reply.text);
    assert!(
        reply.body["error"]["details"][0]["closes_ts"].is_i64(),
        "{}",
        reply.text
    );
    let bare = json!({"date": DAY, "underlying": "NIFTY"});
    let open = post(&held.app, &held.ann, bare).await;
    assert_eq!(open.status, 201, "{}", open.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_bad_attachment_is_refused() {
    let ready = ready().await;
    let work = &ready.work;
    let strategy = work.strategy;
    let with = |edit: &dyn Fn(&mut Value)| {
        let mut body = attached(strategy);
        edit(&mut body);
        body
    };
    for (body, status) in [
        (
            with(&|body| body["strategy"]["strategy_id"] = json!(Uuid::now_v7())),
            404,
        ),
        (
            with(&|body| body["strategy"]["strategy_version"] = json!(9)),
            404,
        ),
        (
            with(&|body| body["strategy"]["fill_model"] = json!("luck")),
            400,
        ),
        (
            with(&|body| body["strategy"]["capital_paise"] = json!(0)),
            400,
        ),
        (with(&|body| body["underlying"] = json!("BANKNIFTY")), 400),
    ] {
        let reply = post(&work.app, &work.owner, body.clone()).await;
        assert_eq!(reply.status, status, "{body}: {}", reply.text);
    }
    let bob = work.app.user(&work.admin, "bob").await;
    let refused = post(&work.app, &bob, attached(strategy)).await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    let spec = edited(|spec| {
        let reads_a_future = "future(\"current\").ltp > 0";
        spec["exit_conditions"] = json!([{"expr": reads_a_future, "exit": "all"}]);
    });
    let made = create(&work.app, &work.owner, "watched", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let expressed: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let reply = post(&work.app, &work.owner, attached(expressed)).await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(
        reply.body["error"]["code"], "unconfigured",
        "{}",
        reply.text
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_strategy_of_another_underlying_is_refused_by_both_names() {
    let ready = ready().await;
    let work = &ready.work;
    let mut body = attached(work.strategy);
    body["underlying"] = json!("SENSEX");
    let reply = post(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    let detail = &reply.body["error"]["details"][0];
    assert_eq!(detail["path"], "strategy_version", "{}", reply.text);
    assert_eq!(
        detail["problem"],
        "version 1 trades NIFTY, and the day asked for is SENSEX's"
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_day_played_through_ends_at_the_days_net_of_the_same_strategys_run() {
    let ready = ready().await;
    let work = &ready.work;
    let (id, grid) = opened(work).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    let last = grid["last_ts"].as_u64().unwrap();
    seek(work, &id, last).await;
    let end = wait_for(&heard, "end").await;
    let net = end["summary"]["net_pnl"]["value"].as_i64().unwrap();
    assert_eq!(net, day_net(&ready).await);
    assert!(
        end["summary"]["trades"]["value"].as_i64().unwrap() > 0,
        "{end}"
    );
    let fills = heard.rows("fill", "fills");
    assert!(!fills.is_empty());
    let fill = &fills[0];
    assert!(
        fill["security_id"].is_u64() && fill["price_paise"].is_i64(),
        "{fill}"
    );
    assert!(
        ["buy", "sell"].contains(&fill["side"].as_str().unwrap()),
        "{fill}"
    );
    assert!(fill["reason"].is_string() && fill["qty"].is_i64(), "{fill}");
    heard.hang_up();
    ready.work.app.stop().await;
}

pub(super) async fn wait_for(heard: &Heard, name: &str) -> Value {
    tokio::time::timeout(Wait::from_secs(20), async {
        loop {
            if let Some(found) = heard.named(name).first() {
                return found.clone();
            }
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn a_seek_back_runs_the_strategy_again_from_the_days_start() {
    let ready = ready().await;
    let work = &ready.work;
    let (id, grid) = opened(work).await;
    let first = grid["first_ts"].as_u64().unwrap();
    let middle = first + (grid["last_ts"].as_u64().unwrap() - first) / 2;
    let holding = seek(work, &id, middle).await;
    let positions = holding["positions"].as_array().unwrap();
    assert!(!positions.is_empty(), "{holding}");
    let position = &positions[0];
    assert!(
        position["leg"].is_u64() && position["qty"].is_i64(),
        "{position}"
    );
    assert!(
        position["avg_paise"].is_i64() && position["ltp_paise"].is_i64(),
        "{position}"
    );
    assert!(holding["pnl"]["charges_paise"].is_i64(), "{holding}");
    let start = seek(work, &id, first).await;
    assert_eq!(start["positions"], json!([]), "{start}");
    let again = seek(work, &id, middle).await;
    assert_eq!(again["positions"], holding["positions"]);
    assert_eq!(again["pnl"], holding["pnl"]);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_the_market_opening_stops_a_playing_replay_with_a_strategy() {
    let ready = ready().await;
    let work = &ready.work;
    crate::hold::switch_hold(&work.app.pool, true).await;
    let (id, _) = opened(work).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    let played = control(&work.app, &work.owner, &id, json!({"action": "play"})).await;
    assert_eq!(played.status, 200, "{}", played.text);
    let open = time::macros::datetime!(2026-11-02 11:00:00 +05:30);
    let by = open - work.app.clock.now_at(time::Duration::ZERO);
    work.app.clock.advance(by);
    let error = wait_for(&heard, "error").await;
    assert_eq!(error["error"]["code"], "market_open", "{error}");
    let after = state_after(&heard, "error").await;
    assert_eq!(after["playing"], false, "{after}");
    heard.hang_up();
    ready.work.app.stop().await;
}

fn drawn_earlier() -> Value {
    edited(|spec| {
        spec["strategy_type"] = json!({"type": "btst", "exit_next_day_at": "09:20:00"});
        spec["timing"]["exit_time"] = Value::Null;
        spec["timing"]["entry"] = json!({"between": ["09:20:00", "12:00:00"]});
        spec["entry"] = json!({
            "type": "range_breakout", "kind": "btst", "source": "spot",
            "range_start": "09:15:00", "range_end": "09:30:00", "breakout": "either", "buffer": {"type": "points", "value_paise": 500},
            "on_high": {"open": ["ce_short"]}, "on_low": {"open": ["pe_short"]},
            "stop_loss_at_range": null, "check_on": {"type": "ltp"},
        });
    })
}

async fn breakout_events(work: &Work, strategy: Uuid, date: &str) -> Vec<Value> {
    let mut body = attached(strategy);
    body["date"] = json!(date);
    let reply = post(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let heard = listen(&work.app, &work.owner, &id).await;
    seek(work, &id, reply.body["grid"]["last_ts"].as_u64().unwrap()).await;
    wait_for(&heard, "end").await;
    heard.hang_up();
    heard.rows("event", "events")
}

#[tokio::test]
async fn a_breakout_on_the_days_before_reads_their_range_and_the_first_day_has_none() {
    let ready = ready().await;
    let work = &ready.work;
    let made = create(&work.app, &work.owner, "drawn", drawn_earlier()).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let unknown = |events: &[Value]| events.iter().any(|event| event["kind"] == "range_unknown");
    let first = breakout_events(work, strategy, "2026-10-19").await;
    assert!(unknown(&first), "{first:?}");
    let later = breakout_events(work, strategy, "2026-10-20").await;
    assert!(!unknown(&later), "{later:?}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_strategy_stays_out_of_a_locked_hold_out_and_a_bare_replay_may_watch_it() {
    let ready = ready().await;
    let work = &ready.work;
    let path = format!("/api/v1/strategies/{}/holdout", work.strategy);
    let body = json!({"from_date": DAY, "to_date": DAY});
    let locked = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(locked.status, 201, "{}", locked.text);
    let reply = post(&work.app, &work.owner, attached(work.strategy)).await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    assert_eq!(
        reply.body["error"]["code"], "holdout_locked",
        "{}",
        reply.text
    );
    let bare = json!({"date": DAY, "underlying": "NIFTY"});
    let watched = post(&work.app, &work.owner, bare).await;
    assert_eq!(watched.status, 201, "{}", watched.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_strategy_with_a_leg_outside_the_chain_is_refused_a_replay() {
    let ready = ready().await;
    let work = &ready.work;
    let spec = edited(|spec| {
        spec["legs"][1]["instrument"] = json!({"type": "future", "slot": "current"});
        spec["legs"][1]["strike"] = Value::Null;
    });
    let made = create(&work.app, &work.owner, "beside the chain", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let reply = post(&work.app, &work.owner, attached(strategy)).await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(
        reply.body["error"]["code"], "unconfigured",
        "{}",
        reply.text
    );
    ready.work.app.stop().await;
}

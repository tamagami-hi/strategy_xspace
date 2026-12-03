use super::attached::{attached_on, post, seek, wait_for};
use super::listen;
use crate::limits::support::{OUTSIDE_THE_WINDOW, Ready, Work, nse_holidays, ready};
use crate::strategy::{create, edited};
use crate::walk_forward_held::plain_run;
use reqwest::Method;
use serde_json::{Value, json};
use time::macros::datetime;
use uuid::Uuid;

const WARMED_DAY: &str = "2026-10-21";
const FIRST_DAY: &str = "2026-10-19";
const MOVING_DAY: &str = "2026-10-26";
const VOL_IN_BAND: &str =
    "realised_vol(spot, 2, 1s) > 0.03468 and realised_vol(spot, 2, 1s) < 0.03475";
const VOL_DECIDED_MS: u64 = datetime!(2026-10-26 09:24:14 +05:30).unix_timestamp() as u64 * 1000;

async fn on_two_bars(work: &Work) -> Uuid {
    on_two_bars_of(work, "spot").await
}

async fn on_two_bars_of(work: &Work, series: &str) -> Uuid {
    let expr = format!("(sma(bar({series}, \"1m\").close, 2) > 0) and time >= 09:20:00");
    on_condition(work, &expr).await
}

async fn on_condition(work: &Work, expr: &str) -> Uuid {
    let spec = edited(|spec| {
        spec["timing"]["entry"] = json!({"between": ["09:20:00", "14:20:00"]});
        spec["timing"]["no_reentry_after"] = Value::Null;
        spec["entry"] = json!({
            "type": "condition",
            "expr": expr,
            "max_entries": 1,
        });
    });
    let made = create(&work.app, &work.owner, "on two bars", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

async fn opened_on(work: &Work, strategy: Uuid, day: &str) -> (String, Value) {
    let reply = post(&work.app, &work.owner, attached_on(strategy, day)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    (id, reply.body["grid"].clone())
}

async fn run_net(work: &Work, run: Uuid) -> i64 {
    let path = format!("/api/v1/runs/{run}/daily?adjustment=base");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    reply.body["days"][0]["net_pnl_paise"]
        .as_i64()
        .unwrap_or_else(|| panic!("{}", reply.text))
}

#[tokio::test]
async fn a_day_with_earlier_days_warms_as_its_run_does_and_ends_at_its_net() {
    let ready = ready().await;
    let work = &ready.work;
    let strategy = on_two_bars(work).await;
    ends_at_its_run_s_net(&ready, strategy).await;
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_straddle_s_bars_warm_and_trade_in_a_replay_as_in_its_run() {
    let ready = ready().await;
    let work = &ready.work;
    let strategy = on_two_bars_of(work, "straddle(\"atm\")").await;
    ends_at_its_run_s_net(&ready, strategy).await;
    ready.work.app.stop().await;
}

async fn ends_at_its_run_s_net(ready: &Ready, strategy: Uuid) {
    let work = &ready.work;
    let run = plain_run(ready, strategy, WARMED_DAY, WARMED_DAY).await;
    let (id, grid) = opened_on(work, strategy, WARMED_DAY).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    seek(work, &id, grid["last_ts"].as_u64().unwrap()).await;
    let end = wait_for(&heard, "end").await;
    assert!(
        end["summary"]["trades"]["value"].as_i64().unwrap() > 0,
        "{end}"
    );
    let net = end["summary"]["net_pnl"]["value"].as_i64().unwrap();
    assert_eq!(net, run_net(work, run).await);
    heard.hang_up();
}

#[tokio::test]
async fn the_archive_s_first_day_has_nothing_before_it_and_stays_unknown() {
    let ready = ready().await;
    let work = &ready.work;
    let strategy = on_two_bars(work).await;
    let (id, grid) = opened_on(work, strategy, FIRST_DAY).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    seek(work, &id, grid["last_ts"].as_u64().unwrap()).await;
    let end = wait_for(&heard, "end").await;
    assert_eq!(end["summary"]["trades"]["value"], 0, "{end}");
    assert!(heard.rows("fill", "fills").is_empty());
    heard.hang_up();
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_seek_back_warms_again_and_reaches_the_same_state() {
    let ready = ready().await;
    let work = &ready.work;
    let strategy = on_two_bars(work).await;
    let (id, grid) = opened_on(work, strategy, WARMED_DAY).await;
    let first = grid["first_ts"].as_u64().unwrap();
    let middle = first + (grid["last_ts"].as_u64().unwrap() - first) / 2;
    let holding = seek(work, &id, middle).await;
    assert_ne!(holding["positions"], json!([]), "{holding}");
    let start = seek(work, &id, first).await;
    assert_eq!(start["positions"], json!([]), "{start}");
    let again = seek(work, &id, middle).await;
    assert_eq!(again["positions"], holding["positions"]);
    assert_eq!(again["pnl"], holding["pnl"]);
    ready.work.app.stop().await;
}

async fn vol_replay(holidays: &[&str]) -> (Vec<u64>, Vec<Value>) {
    let ready = ready().await;
    let work = &ready.work;
    nse_holidays(work, holidays).await;
    let strategy = on_condition(work, VOL_IN_BAND).await;
    let (id, grid) = opened_on(work, strategy, MOVING_DAY).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    seek(work, &id, grid["last_ts"].as_u64().unwrap()).await;
    wait_for(&heard, "end").await;
    let fills = heard.rows("fill", "fills");
    let decided = fills
        .iter()
        .filter(|fill| fill["reason"] == "entry")
        .filter_map(|fill| fill["decision_ts"].as_u64())
        .collect();
    let unknown = heard
        .rows("event", "events")
        .into_iter()
        .filter(|event| event["kind"] == "realised_vol_unknown")
        .map(|event| serde_json::from_str(event["detail"].as_str().unwrap()).unwrap())
        .collect();
    heard.hang_up();
    ready.work.app.stop().await;
    (decided, unknown)
}

#[tokio::test]
async fn a_replay_s_realised_vol_is_annualised_by_the_260_sessions_before_its_day() {
    let (decided, unknown) = vol_replay(&OUTSIDE_THE_WINDOW).await;
    assert_eq!(decided, [VOL_DECIDED_MS, VOL_DECIDED_MS]);
    assert_eq!(unknown, Vec::<Value>::new());
}

#[tokio::test]
async fn a_replay_over_a_year_without_holiday_rows_names_it_and_never_enters() {
    let (decided, unknown) = vol_replay(&OUTSIDE_THE_WINDOW[1..]).await;
    assert_eq!(decided, Vec::<u64>::new());
    let cause = json!({ "cause": "no_holiday_rows", "exchange": "NSE", "years": [2025] });
    assert_eq!(unknown, [cause]);
}

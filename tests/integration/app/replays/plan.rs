use super::as_a_run::{Setup, the_same_end};
use super::attached::{attached_on, post, seek};
use crate::limits::support::{Ready, ready};
use reqwest::Method;
use serde_json::{Value, json};

const ADMIN_PLANS: &str = "/api/v1/admin/brokerage-plans";
const DAY: &str = "2026-10-26";
pub(super) const LATER: &str = "2026-10-27";
const EXCL_BROKERAGE: &str = "excl. brokerage";

pub(super) async fn plan_from(ready: &Ready, name: &str, from: &str) -> Value {
    let work = &ready.work;
    let plan = json!({
        "name": name, "instrument_kind": "index_option", "per_order_paise": 2000,
        "effective_from": from,
    });
    let entered = work
        .app
        .call(Method::POST, ADMIN_PLANS, &work.admin, Some(plan))
        .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    entered.body["id"].clone()
}

fn with_plan(plan: Value) -> Setup {
    Setup {
        model: "next_touch",
        delay: Value::Null,
        plan,
    }
}

fn component<'a>(summary: &'a Value, part: &str) -> &'a Value {
    &summary["charges_by_component"]["value"][part]
}

fn labelled(summary: &Value) -> bool {
    let labels = summary["labels"].as_array();
    let labels = labels.unwrap_or_else(|| panic!("no labels in {summary}"));
    labels.contains(&json!(EXCL_BROKERAGE))
}

fn causes(end: &Value) -> &Vec<Value> {
    let causes = end["unknown"]["causes"].as_array();
    causes.unwrap_or_else(|| panic!("no causes in {end}"))
}

#[tokio::test]
async fn a_replay_with_a_plan_gives_its_run_s_brokerage_gst_and_every_charge() {
    let ready = ready().await;
    let plan = plan_from(&ready, "Flat", "2026-10-01").await;
    let strategy = ready.work.strategy;
    let (fills, end) = the_same_end(&ready, strategy, DAY, &with_plan(plan)).await;
    assert!(!fills.is_empty());
    let summary = &end["summary"];
    let brokerage = component(summary, "brokerage").as_i64();
    assert!(brokerage.is_some_and(|paise| paise > 0), "{summary}");
    assert!(component(summary, "gst").as_i64().is_some(), "{summary}");
    assert!(!summary["net_pnl"]["value"].is_null(), "{summary}");
    assert!(!labelled(summary), "{summary}");
    let parts: Vec<&Value> = causes(&end).iter().map(|cause| &cause["part"]).collect();
    assert!(!parts.contains(&&json!("brokerage")), "{end}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_replay_without_a_plan_stays_excl_brokerage() {
    let ready = ready().await;
    let strategy = ready.work.strategy;
    let (_, end) = the_same_end(&ready, strategy, DAY, &with_plan(Value::Null)).await;
    let summary = &end["summary"];
    assert!(labelled(summary), "{summary}");
    assert_eq!(component(summary, "brokerage"), &json!(0), "{summary}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_plan_with_no_row_for_the_day_makes_brokerage_unknown_with_its_cause() {
    let ready = ready().await;
    let plan = plan_from(&ready, "Late", LATER).await;
    let strategy = ready.work.strategy;
    let (fills, end) = the_same_end(&ready, strategy, DAY, &with_plan(plan)).await;
    let summary = &end["summary"];
    assert!(component(summary, "brokerage").is_null(), "{summary}");
    assert!(summary["net_pnl"]["value"].is_null(), "{summary}");
    assert!(!summary["gross_pnl"]["value"].is_null(), "{summary}");
    let causes = causes(&end);
    let place = causes.iter().position(|cause| cause["part"] == "brokerage");
    let place = place.unwrap_or_else(|| panic!("no brokerage in {end}"));
    let cause = &causes[place];
    assert_eq!(cause["fills"], json!(fills.len()), "{cause}");
    assert_eq!(cause["first_day"], DAY, "{cause}");
    assert_eq!(
        cause["no_plan_row"],
        json!([{ "plan": "Late", "instrument_kind": "index_option", "from": LATER }])
    );
    let net = end["unknown"]["metrics"]["net_pnl"].as_array();
    assert!(
        net.is_some_and(|places| places.contains(&json!(place))),
        "{end}"
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_plan_that_does_not_exist_is_refused() {
    let ready = ready().await;
    let work = &ready.work;
    let mut asked = attached_on(work.strategy, DAY);
    asked["strategy"]["brokerage_plan_id"] = json!(987_654);
    let reply = post(&work.app, &work.owner, asked).await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    let field = &reply.body["error"]["details"][0]["path"];
    assert_eq!(field, "brokerage_plan_id", "{}", reply.text);
    ready.work.app.stop().await;
}

async fn pnl_at_middle(ready: &Ready, plan: Value) -> Value {
    let work = &ready.work;
    let mut asked = attached_on(work.strategy, DAY);
    asked["strategy"]["brokerage_plan_id"] = plan;
    let reply = post(&work.app, &work.owner, asked).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let grid = &reply.body["grid"];
    let first = grid["first_ts"].as_u64().unwrap();
    let middle = first + (grid["last_ts"].as_u64().unwrap() - first) / 2;
    seek(work, &id, middle).await["pnl"].clone()
}

#[tokio::test]
async fn the_state_says_a_plan_s_brokerage_is_at_least_while_no_freeze_is_in_force() {
    let ready = ready().await;
    let plan = plan_from(&ready, "Flat", "2026-10-01").await;
    let planned = pnl_at_middle(&ready, plan).await;
    assert_eq!(planned["brokerage_at_least"], json!(true), "{planned}");
    let unplanned = pnl_at_middle(&ready, Value::Null).await;
    assert_eq!(unplanned["brokerage_at_least"], json!(false), "{unplanned}");
    ready.work.app.stop().await;
}

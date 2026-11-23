use crate::limits::support::{Ready, archived, finished, ready};
use crate::runs::run_body;
use reqwest::Method;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const ADMIN_PLANS: &str = "/api/v1/admin/brokerage-plans";
const PLAN_STARTS: &str = "2026-10-22";

async fn late_plan_run() -> Ready {
    let work = archived().await;
    let plan = json!({
        "name": "Late", "instrument_kind": "index_option", "per_order_paise": 2000,
        "effective_from": PLAN_STARTS,
    });
    let entered = work
        .app
        .call(Method::POST, ADMIN_PLANS, &work.admin, Some(plan))
        .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    let mut body = run_body(work.strategy, "2026-10-19", "2026-10-28");
    body["brokerage_plan_id"] = entered.body["id"].clone();
    finished(work, body).await
}

async fn read(ready: &Ready, path: &str) -> Value {
    let work = &ready.work;
    let path = format!("/api/v1/runs/{}/{path}", ready.run);
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

fn rows<'a>(body: &'a Value, key: &str) -> &'a Vec<Value> {
    body[key].as_array().unwrap()
}

fn names(row: &Value) -> Vec<&str> {
    row["unknown"]
        .as_array()
        .unwrap_or_else(|| panic!("no unknown on {row}"))
        .iter()
        .map(|part| part.as_str().unwrap())
        .collect()
}

fn before_the_plan(date: &Value) -> bool {
    date.as_str().unwrap() < PLAN_STARTS
}

#[tokio::test]
async fn a_plan_that_starts_mid_range_names_brokerage_its_fills_its_days_and_the_plans_first_day() {
    let ready = late_plan_run().await;
    let fills = read(&ready, "fills?limit=500").await;
    let unpriced: Vec<&Value> = rows(&fills, "items")
        .iter()
        .filter(|fill| fill["charge_components_nano_paise"]["brokerage"].is_null())
        .collect();
    assert!(!unpriced.is_empty(), "{fills}");
    assert!(unpriced.iter().all(|fill| before_the_plan(&fill["date"])));
    let days: BTreeSet<&str> = unpriced
        .iter()
        .map(|fill| fill["date"].as_str().unwrap())
        .collect();
    let read = read(&ready, "metrics?adjustment=base").await;
    let metrics = &read["metrics"];
    assert!(metrics["net_pnl"]["value"].is_null(), "{metrics}");
    assert!(!metrics["gross_pnl"]["value"].is_null(), "{metrics}");
    let causes = rows(&read["unknown"], "causes");
    let place = causes
        .iter()
        .position(|cause| cause["part"] == "brokerage")
        .unwrap_or_else(|| panic!("no brokerage in {causes:?}"));
    let brokerage = &causes[place];
    assert_eq!(brokerage["fills"], json!(unpriced.len()), "{brokerage}");
    assert_eq!(brokerage["days"], json!(days.len()), "{brokerage}");
    assert_eq!(brokerage["first_day"], "2026-10-19");
    assert_eq!(brokerage["last_day"], "2026-10-21");
    assert_eq!(
        brokerage["no_plan_row"],
        json!([{ "plan": "Late", "instrument_kind": "index_option", "from": PLAN_STARTS }])
    );
    let named = &read["unknown"]["metrics"];
    for key in [
        "net_pnl",
        "win_rate",
        "sharpe_lo",
        "charges",
        "max_drawdown",
    ] {
        let places = named[key]
            .as_array()
            .unwrap_or_else(|| panic!("{key}: {named}"));
        assert!(places.contains(&json!(place)), "{key}: {named}");
    }
    assert!(named.get("gross_pnl").is_none(), "{named}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn each_trade_day_and_breakdown_row_names_what_it_lacks() {
    let ready = late_plan_run().await;
    let trades = read(&ready, "trades?adjustment=base&limit=500").await;
    let items = rows(&trades, "items");
    assert!(
        items
            .iter()
            .any(|trade| before_the_plan(&trade["entry_date"]))
    );
    for trade in items {
        let early = before_the_plan(&trade["entry_date"]);
        assert_eq!(names(trade).contains(&"brokerage"), early, "{trade}");
        assert_eq!(trade["net_pnl_nano_paise"].is_null(), early, "{trade}");
    }
    let early = items
        .iter()
        .filter(|trade| before_the_plan(&trade["entry_date"]))
        .count();
    let page = &trades["unknown"];
    assert_eq!(page["trades"], json!(early), "{page}");
    let parts = page["parts"].as_array().unwrap_or_else(|| panic!("{page}"));
    assert!(parts.contains(&json!("brokerage")), "{page}");
    let days = read(&ready, "daily?adjustment=base").await;
    for day in rows(&days, "days").iter().filter(|day| day["trades"] != 0) {
        let early = before_the_plan(&day["date"]);
        assert_eq!(names(day).contains(&"brokerage"), early, "{day}");
    }
    let broken = read(&ready, "breakdown?adjustment=base&by=month").await;
    let month = &rows(&broken, "rows")[0];
    assert!(month["net_pnl_paise"].is_null(), "{month}");
    assert!(names(month).contains(&"brokerage"), "{month}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_run_with_every_part_known_names_no_cause() {
    let ready = ready().await;
    let read = read(&ready, "metrics?adjustment=base").await;
    assert!(!read["metrics"]["net_pnl"]["value"].is_null(), "{read}");
    assert!(
        read["unknown"]["metrics"].get("net_pnl").is_none(),
        "{read}"
    );
    let parts: Vec<&Value> = rows(&read["unknown"], "causes")
        .iter()
        .map(|cause| &cause["part"])
        .collect();
    assert!(!parts.contains(&&json!("brokerage")), "{parts:?}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn compare_names_each_runs_causes_beside_its_metrics() {
    let ready = late_plan_run().await;
    let work = &ready.work;
    let body = json!({ "run_ids": [ready.run] });
    let reply = work
        .app
        .call(
            Method::POST,
            "/api/v1/runs/compare",
            &work.owner,
            Some(body),
        )
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let run = &rows(&reply.body, "runs")[0];
    let causes = rows(&run["unknown"], "causes");
    assert!(
        causes.iter().any(|cause| cause["part"] == "brokerage"),
        "{run}"
    );
    assert!(run["unknown"]["metrics"]["net_pnl"].is_array(), "{run}");
    ready.work.app.stop().await;
}

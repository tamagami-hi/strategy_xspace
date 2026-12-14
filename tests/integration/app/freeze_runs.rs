use crate::limits::support::{Ready, archived, finished};
use crate::runs::run_body;
use reqwest::Method;
use serde_json::{Value, json};

const ADMIN_PLANS: &str = "/api/v1/admin/brokerage-plans";
const ADMIN_FREEZES: &str = "/api/v1/admin/freeze-quantities";
const FLOOR: &str = "brokerage at least: no freeze quantity in force";
const PER_ORDER_NANO: i128 = 2_000 * 1_000_000_000;

async fn planned_run(freeze_qty: Option<i64>) -> Ready {
    let work = archived().await;
    let app = &work.app;
    let plan = json!({"name": "Flat", "instrument_kind": "index_option", "per_order_paise": 2000,
                      "effective_from": "2026-01-01"});
    let entered = app
        .call(Method::POST, ADMIN_PLANS, &work.admin, Some(plan))
        .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    if let Some(freeze_qty) = freeze_qty {
        let freeze = json!({"underlying": "NIFTY", "instrument_kind": "index_option",
                            "freeze_qty": freeze_qty, "effective_from": "2026-01-01"});
        let reply = app
            .call(Method::POST, ADMIN_FREEZES, &work.admin, Some(freeze))
            .await;
        assert_eq!(reply.status, 201, "{}", reply.text);
    }
    let mut body = run_body(work.strategy, "2026-10-19", "2026-10-21");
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

fn brokerage(fill: &Value) -> i128 {
    let text = fill["charge_components_nano_paise"]["brokerage"].as_str();
    text.unwrap().parse().unwrap()
}

fn labels(metrics: &Value) -> Vec<&str> {
    let labels = metrics["labels"].as_array().unwrap();
    labels.iter().map(|label| label.as_str().unwrap()).collect()
}

#[tokio::test]
async fn an_order_above_the_freeze_quantity_pays_brokerage_on_each_slice_in_the_run_and_its_views()
{
    let ready = planned_run(Some(30)).await;
    let fills = read(&ready, "fills?limit=500").await;
    let items = fills["items"].as_array().unwrap();
    assert!(!items.is_empty());
    for fill in items {
        let quantity = fill["quantity"].as_i64().unwrap();
        let orders = (quantity + 29) / 30;
        assert!(orders > 1, "{fill}");
        assert_eq!(fill["brokerage_orders"], json!(orders), "{fill}");
        assert_eq!(fill["freeze_qty"], json!(30), "{fill}");
        assert_eq!(
            brokerage(fill),
            i128::from(orders) * PER_ORDER_NANO,
            "{fill}"
        );
    }
    let base = read(&ready, "metrics?adjustment=base").await;
    assert!(!labels(&base["metrics"]).contains(&FLOOR), "{base}");
    let work = &ready.work;
    let path = format!("/api/v1/runs/{}/adjustments", ready.run);
    let body = json!({"settings": {"slippage_pct": "1.0"}});
    let adjusted = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert!(adjusted.status < 300, "{}", adjusted.text);
    let viewed = &adjusted.body["metrics"];
    let component = |metrics: &Value| metrics["charges_by_component"]["value"]["brokerage"].clone();
    assert_eq!(component(viewed), component(&base["metrics"]));
    assert!(!labels(viewed).contains(&FLOOR), "{viewed}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_no_freeze_quantity_in_force_each_fill_is_one_order_and_its_brokerage_a_floor() {
    let ready = planned_run(None).await;
    let fills = read(&ready, "fills?limit=500").await;
    for fill in fills["items"].as_array().unwrap() {
        assert_eq!(fill["brokerage_orders"], json!(1), "{fill}");
        assert!(fill["freeze_qty"].is_null(), "{fill}");
        assert_eq!(brokerage(fill), PER_ORDER_NANO, "{fill}");
    }
    let base = read(&ready, "metrics?adjustment=base").await;
    assert!(labels(&base["metrics"]).contains(&FLOOR), "{base}");
    ready.work.app.stop().await;
}

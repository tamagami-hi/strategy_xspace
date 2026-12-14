use super::book::{atm, book_of, option, oracle, order};
use super::{REPLAYS, app_at, opened};
use crate::app::{Auth, Reply, START, TestApp};
use reqwest::Method;
use serde_json::{Value, json};

const EXPIRY: &str = "2026-09-01";
const PLAN_BROKERAGE_WITH_GST: i64 = 2_000 + 360;

async fn charging(app: &TestApp, auth: &Auth, id: &str, body: Value) -> Reply {
    let path = format!("{REPLAYS}/{id}/book/charges");
    app.call(Method::PUT, &path, auth, Some(body)).await
}

async fn flat_plan(app: &TestApp, admin: &Auth) -> Value {
    let plan = json!({
        "name": "Flat", "instrument_kind": "index_option", "per_order_paise": 2_000,
        "effective_from": "2026-01-01",
    });
    let path = "/api/v1/admin/brokerage-plans";
    let entered = app.call(Method::POST, path, admin, Some(plan)).await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    entered.body["id"].clone()
}

#[tokio::test]
async fn the_manual_book_shows_charges_only_once_turned_on_and_its_net_is_the_gross_less_them() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let strike = atm(&day, day.second(0));
    let sold = order(&app, &admin, &id, option("CE", EXPIRY, strike, "sell", 1)).await;
    assert_eq!(sold.status, 200, "{}", sold.text);
    let off = book_of(&app, &admin, &id, "").await.body;
    assert_eq!(off["charges"], Value::Null, "{off}");
    let on = charging(&app, &admin, &id, json!({"on": true})).await;
    assert_eq!(on.status, 200, "{}", on.text);
    let charges = &on.body["charges"];
    assert_eq!(charges["plan"], Value::Null, "{charges}");
    let excl = charges["charges_paise"].as_i64().unwrap();
    assert!(excl > 0, "{charges}");
    let gross = on.body["total_paise"].as_i64().unwrap();
    assert_eq!(charges["net_paise"], gross - excl, "{charges}");
    assert_eq!(charges["unknown"], json!([]), "{charges}");
    let plan = flat_plan(&app, &admin).await;
    let asked = json!({"on": true, "brokerage_plan_id": plan});
    let planned = charging(&app, &admin, &id, asked).await;
    assert_eq!(planned.status, 200, "{}", planned.text);
    let charges = &planned.body["charges"];
    assert_eq!(charges["plan"], "Flat", "{charges}");
    assert_eq!(charges["plan_id"], plan, "{charges}");
    let with_plan = excl + PLAN_BROKERAGE_WITH_GST;
    assert_eq!(charges["charges_paise"], with_plan, "{charges}");
    let state = app
        .call(Method::GET, &format!("{REPLAYS}/{id}"), &admin, None)
        .await;
    assert_eq!(
        state.body["pnl"]["charges_paise"], with_plan,
        "{}",
        state.text
    );
    assert_eq!(state.body["book"]["charges"], *charges, "{}", state.text);
    let nowhere = json!({"on": true, "brokerage_plan_id": 999_999});
    let refused = charging(&app, &admin, &id, nowhere).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    let turned_off = charging(&app, &admin, &id, json!({"on": false})).await;
    assert_eq!(turned_off.status, 200, "{}", turned_off.text);
    assert_eq!(turned_off.body["charges"], Value::Null);
    let ann = app.user(&admin, "ann").await;
    assert_eq!(
        charging(&app, &ann, &id, json!({"on": true})).await.status,
        404
    );
    app.stop().await;
}

use crate::app::TestApp;
use reqwest::Method;
use serde_json::{Value, json};

const FREEZES: &str = "/api/v1/admin/freeze-quantities";

async fn audited(app: &TestApp, action: &str) -> Vec<(String, Option<Value>)> {
    sqlx::query_as("select target_id, detail from audit_events where action = $1 order by id")
        .bind(action)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn freeze_quantities_start_empty_and_are_entered_verified_and_changed_with_their_audit() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let none = app.call(Method::GET, FREEZES, &admin, None).await;
    assert_eq!(none.status, 200, "{}", none.text);
    assert_eq!(none.body["items"], json!([]));
    let entry = json!({"underlying": "NIFTY", "instrument_kind": "index_option",
                       "freeze_qty": 1800, "effective_from": "2026-07-01"});
    let entered = app
        .call(Method::POST, FREEZES, &admin, Some(entry.clone()))
        .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    assert_eq!(
        (
            &entered.body["source"],
            &entered.body["verified"],
            &entered.body["freeze_qty"]
        ),
        (&json!("entered by admin"), &json!(false), &json!(1800))
    );
    let again = app.call(Method::POST, FREEZES, &admin, Some(entry)).await;
    assert_eq!(again.status, 409, "{}", again.text);
    let id = entered.body["id"].as_i64().unwrap();
    let row = format!("{FREEZES}/{id}");
    let verified = app
        .call(Method::POST, &format!("{row}/verify"), &admin, None)
        .await;
    assert_eq!(verified.body["verified"], true, "{}", verified.text);
    let change = json!({"underlying": "NIFTY", "instrument_kind": "index_option",
                        "freeze_qty": 3510, "effective_from": "2026-07-01", "note": "raised"});
    let changed = app.call(Method::PATCH, &row, &admin, Some(change)).await;
    assert_eq!(changed.status, 200, "{}", changed.text);
    assert_eq!(
        (&changed.body["freeze_qty"], &changed.body["verified"]),
        (&json!(3510), &json!(false))
    );
    let listed = app.call(Method::GET, FREEZES, &admin, None).await;
    assert_eq!(listed.body["items"], json!([changed.body]));
    for action in [
        "freeze_quantity_entered",
        "freeze_quantity_verified",
        "freeze_quantity_changed",
    ] {
        let events = audited(&app, action).await;
        assert_eq!(events.len(), 1, "{action}");
        assert_eq!(events[0].0, id.to_string(), "{action}");
    }
    let bad = json!({"underlying": " ", "instrument_kind": "equity",
                     "freeze_qty": 0, "effective_from": "July"});
    let refused = app.call(Method::POST, FREEZES, &admin, Some(bad)).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    let paths: Vec<&str> = refused.body["error"]["details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|detail| detail["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            "underlying",
            "instrument_kind",
            "freeze_qty",
            "effective_from"
        ]
    );
    let user = app.user(&admin, "teammate").await;
    let hidden = app.call(Method::GET, FREEZES, &user, None).await;
    assert_eq!(hidden.status, 403, "{}", hidden.text);
    app.stop().await;
}

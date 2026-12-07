use crate::app::{Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};

pub const SPECIAL: &str = "/api/v1/admin/special-sessions";

pub fn muhurat(date: &str) -> Value {
    json!({
        "date": date, "exchange": "NSE", "segment": "fo", "open": "11:40", "close": "14:00:02",
        "label": "Muhurat", "source": "NSE circular", "note": " evening "
    })
}

pub async fn entered(app: &TestApp, admin: &Auth, body: Value) -> Reply {
    app.call(Method::POST, SPECIAL, admin, Some(body)).await
}

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

fn paths(reply: &Reply) -> Vec<&str> {
    reply.body["error"]["details"]
        .as_array()
        .map(|details| details.iter().filter_map(|d| d["path"].as_str()).collect())
        .unwrap_or_default()
}

async fn audited(app: &TestApp, action: &str) -> Vec<(String, Value)> {
    sqlx::query_as(
        "select target_id, detail from audit_events where action = $1 and target_kind = \
         'special_session' order by id",
    )
    .bind(action)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn the_admin_enters_lists_and_removes_a_special_session_with_its_audit() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let first = entered(&app, &admin, muhurat("2026-11-08")).await;
    assert_eq!(first.status, 201, "{}", first.text);
    assert_eq!(
        (
            &first.body["open"],
            &first.body["close"],
            &first.body["note"]
        ),
        (&json!("11:40:00"), &json!("14:00:02"), &json!("evening"))
    );
    assert_eq!(first.body["entered_by"]["username"], "admin");
    let again = entered(&app, &admin, muhurat("2026-11-08")).await;
    assert_eq!(code(&again), (409, Some("conflict")));
    let mut bse = muhurat("2026-11-08");
    bse["exchange"] = json!("BSE");
    assert_eq!(entered(&app, &admin, bse).await.status, 201);
    let odd = json!({
        "date": "2026-11-31", "exchange": "MCX", "segment": "eq", "open": "14:00",
        "close": "13:00", "label": " ", "source": ""
    });
    let refused = entered(&app, &admin, odd).await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert_eq!(
        paths(&refused),
        ["date", "exchange", "segment", "close", "label", "source"]
    );
    let listed = app.call(Method::GET, SPECIAL, &admin, None).await;
    let rows: Vec<(&str, &str)> = listed.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            let date = item["date"].as_str().unwrap();
            (date, item["exchange"].as_str().unwrap())
        })
        .collect();
    assert_eq!(rows, [("2026-11-08", "BSE"), ("2026-11-08", "NSE")]);
    let one = format!("{SPECIAL}/{}", first.body["id"]);
    let removed = app.call(Method::DELETE, &one, &admin, None).await;
    assert_eq!(removed.status, 204, "{}", removed.text);
    assert_eq!(
        app.call(Method::DELETE, &one, &admin, None).await.status,
        404
    );
    let gone = audited(&app, "special_session_removed").await;
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].0, first.body["id"].to_string());
    assert_eq!(gone[0].1["date"], "2026-11-08");
    assert_eq!(audited(&app, "special_session_entered").await.len(), 2);
    app.stop().await;
}

#[tokio::test]
async fn every_special_session_route_is_forbidden_to_a_user() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let made = entered(&app, &admin, muhurat("2026-11-08")).await;
    let user = app.user(&admin, "teammate").await;
    let one = format!("{SPECIAL}/{}", made.body["id"]);
    for (method, path) in [
        (Method::GET, SPECIAL.to_string()),
        (Method::POST, SPECIAL.to_string()),
        (Method::DELETE, one.clone()),
    ] {
        let reply = app
            .call(method.clone(), &path, &user, Some(muhurat("2026-11-09")))
            .await;
        assert_eq!(code(&reply), (403, Some("forbidden")), "{method} {path}");
    }
    let left: i64 = sqlx::query_scalar("select count(*) from special_sessions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(left, 1);
    let without = app
        .call(Method::DELETE, &one, &admin.without_csrf(), None)
        .await;
    assert_eq!(code(&without), (403, Some("csrf")));
    app.stop().await;
}

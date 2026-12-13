use crate::app::{Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;

const SPANS: &str = "/api/v1/admin/market-event-spans";

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

fn span(first: &str, last: &str) -> Value {
    json!({"first_day": first, "last_day": last, "source": " RBI's MPC calendar & the Union Budget's dates "})
}

async fn audit(app: &TestApp, action: &str) -> Vec<(String, Value)> {
    sqlx::query_as("select target_id, detail from audit_events where action = $1 order by id")
        .bind(action)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn count(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from market_event_spans")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_span_the_event_table_lists_in_full_is_entered_listed_and_removed_with_its_audits() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let empty = app.call(Method::GET, SPANS, &admin, None).await;
    assert_eq!(empty.status, 200, "{}", empty.text);
    assert_eq!(empty.body, json!({"items": []}));
    let mut entered = Vec::new();
    for (first, last) in [("2025-01-01", "2025-12-31"), ("2026-01-01", "2026-06-30")] {
        let reply = app
            .call(Method::POST, SPANS, &admin, Some(span(first, last)))
            .await;
        assert_eq!(reply.status, 201, "{}", reply.text);
        assert_eq!(reply.body["first_day"], first);
        assert_eq!(reply.body["last_day"], last);
        assert_eq!(
            reply.body["source"],
            "RBI's MPC calendar & the Union Budget's dates"
        );
        assert_eq!(reply.body["entered_by"]["username"], "admin");
        assert_eq!(
            reply.body["entered_ts"],
            app.clock.now().unix_timestamp() * 1000
        );
        let again = app
            .call(Method::POST, SPANS, &admin, Some(span(first, last)))
            .await;
        assert_eq!(code(&again), (409, Some("conflict")), "{}", again.text);
        entered.push((reply.body["id"].as_i64().unwrap().to_string(), reply.body));
    }
    let listed = app.call(Method::GET, SPANS, &admin, None).await;
    assert_eq!(
        listed.body["items"],
        json!([entered[1].1.clone(), entered[0].1.clone()])
    );
    assert_eq!(audit(&app, "market_event_span_entered").await, entered);
    for (id, _) in &entered {
        let path = format!("{SPANS}/{id}");
        assert_eq!(
            app.call(Method::DELETE, &path, &admin, None).await.status,
            204
        );
        let missing = app.call(Method::DELETE, &path, &admin, None).await;
        assert_eq!(code(&missing), (404, Some("not_found")));
    }
    assert_eq!(audit(&app, "market_event_span_removed").await, entered);
    assert_eq!(count(&app).await, 0);
    app.stop().await;
}

#[tokio::test]
async fn a_span_ending_before_it_starts_or_missing_a_field_is_refused_and_writes_nothing() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let bad = json!({"first_day": "2026-02-30", "last_day": "someday", "source": " "});
    let reply = app.call(Method::POST, SPANS, &admin, Some(bad)).await;
    assert_eq!(
        code(&reply),
        (400, Some("validation_failed")),
        "{}",
        reply.text
    );
    let paths: Vec<_> = reply.body["error"]["details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["path"].clone())
        .collect();
    assert_eq!(
        paths,
        [json!("first_day"), json!("last_day"), json!("source")]
    );
    let backwards = app
        .call(
            Method::POST,
            SPANS,
            &admin,
            Some(span("2026-03-02", "2026-03-01")),
        )
        .await;
    assert_eq!(code(&backwards), (400, Some("validation_failed")));
    assert_eq!(backwards.body["error"]["details"][0]["path"], "last_day");
    for body in [
        json!({}),
        json!({"first_day": "2026-01-01", "last_day": "2026-01-02", "source": "s", "entered_by": "caller"}),
    ] {
        let reply = app.call(Method::POST, SPANS, &admin, Some(body)).await;
        assert_eq!(code(&reply), (400, Some("bad_request")), "{}", reply.text);
    }
    for id in ["not-an-id", "0", "999999"] {
        let reply = app
            .call(Method::DELETE, &format!("{SPANS}/{id}"), &admin, None)
            .await;
        assert_eq!(code(&reply), (404, Some("not_found")));
    }
    assert!(audit(&app, "market_event_span_entered").await.is_empty());
    assert_eq!(count(&app).await, 0);
    app.stop().await;
}

#[tokio::test]
async fn only_a_signed_in_admin_with_the_csrf_token_changes_the_spans() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "teammate").await;
    let mut wrong_csrf = admin.clone();
    wrong_csrf.csrf = user.csrf.clone();
    for (method, path, body) in [
        (Method::GET, SPANS.to_string(), None),
        (
            Method::POST,
            SPANS.to_string(),
            Some(span("2026-01-01", "2026-01-31")),
        ),
        (Method::DELETE, format!("{SPANS}/1"), None),
    ] {
        let reply = app.call(method.clone(), &path, &user, body.clone()).await;
        assert_eq!(code(&reply), (403, Some("forbidden")), "{method} {path}");
        if method != Method::GET {
            for auth in [&admin.without_csrf(), &wrong_csrf] {
                let reply = app.call(method.clone(), &path, auth, body.clone()).await;
                assert_eq!(code(&reply), (403, Some("csrf")), "{method} {path}");
            }
        }
    }
    assert_eq!(count(&app).await, 0);
    app.stop().await;
}

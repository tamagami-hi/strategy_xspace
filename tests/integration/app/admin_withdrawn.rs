use crate::admin_market::{CHECK, page, settled, with_archive};
use crate::app::TestApp;
use reqwest::Method;
use serde_json::{Value, json};

const WITHDRAWN: &str = "/api/v1/admin/market/withdrawn";

fn day(date: &str, source: &str, reason: &str) -> Value {
    json!({"date": date, "source": source, "reason": reason})
}

#[tokio::test]
async fn the_admin_lists_source_days_as_withdrawn_audited_and_the_rebuild_takes_them() {
    let app = with_archive().await;
    let admin = app.admin().await;
    settled(&app).await;
    assert_eq!(page(&app, &admin).await["registry"]["withdrawn"], json!([]));
    let range = json!({"from": "2026-08-31", "to": "2026-09-01", "reason": "moved aside"});
    let listed = app.call(Method::POST, WITHDRAWN, &admin, Some(range)).await;
    assert_eq!(listed.status, 200, "{}", listed.text);
    assert_eq!(listed.body["listed"], 3);
    let expected = json!([
        day("2026-08-31", "INDICES/NIFTY", "moved aside"),
        day("2026-09-01", "INDICES/BANKNIFTY", "moved aside"),
        day("2026-09-01", "INDICES/NIFTY", "moved aside"),
    ]);
    assert_eq!(listed.body["withdrawn"], expected);
    let one = json!({"from": "2026-10-29", "to": "2026-10-29", "source": "INDICES/NIFTY", "reason": "SRC-9"});
    let again = app.call(Method::POST, WITHDRAWN, &admin, Some(one)).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(again.body["listed"], 1);
    let shown = page(&app, &admin).await["registry"]["withdrawn"].clone();
    assert_eq!(shown.as_array().unwrap().len(), 4);
    assert_eq!(shown[3], day("2026-10-29", "INDICES/NIFTY", "SRC-9"));
    let details: Vec<Value> = sqlx::query_scalar(
        "select detail from audit_events where action = 'registry_withdrawn' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(details.len(), 2);
    assert_eq!(details[0]["listed"], 3);
    assert_eq!(details[0]["reason"], "moved aside");
    assert_eq!(details[1]["source"], "INDICES/NIFTY");
    let asked = app.call(Method::POST, CHECK, &admin, None).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    settled(&app).await;
    let rebuild = page(&app, &admin).await["registry"]["last_rebuild"].clone();
    assert_eq!(rebuild["reproduced"], true, "{rebuild}");
    assert_eq!(
        (&rebuild["source_days"], &rebuild["withdrawn"]),
        (&json!(1), &json!(4))
    );
    app.stop().await;
}

#[tokio::test]
async fn a_withdrawal_is_refused_naming_what_is_wrong_and_nothing_is_listed() {
    let app = with_archive().await;
    let admin = app.admin().await;
    settled(&app).await;
    let long = "x".repeat(501);
    let cases = [
        (
            json!({"from": "2026-08-31", "to": "2026-09-01", "reason": "  "}),
            "reason",
        ),
        (
            json!({"from": "2026-08-31", "to": "2026-09-01", "reason": long}),
            "reason",
        ),
        (
            json!({"from": "2026-13-01", "to": "2026-09-01", "reason": "x"}),
            "from",
        ),
        (
            json!({"from": "2026-09-01", "to": "2026-08-31", "reason": "x"}),
            "to",
        ),
        (
            json!({"from": "2026-08-31", "to": "2026-09-01", "source": "", "reason": "x"}),
            "source",
        ),
        (
            json!({"from": "2026-11-24", "to": "2026-11-24", "reason": "x"}),
            "from",
        ),
        (
            json!({"from": "2026-08-27", "to": "2026-10-29", "source": "INDICES/SENSEX", "reason": "x"}),
            "from",
        ),
    ];
    for (body, path) in cases {
        let refused = app
            .call(Method::POST, WITHDRAWN, &admin, Some(body.clone()))
            .await;
        assert_eq!(refused.status, 400, "{body}: {}", refused.text);
        assert_eq!(refused.body["error"]["code"], "validation_failed", "{body}");
        assert_eq!(refused.body["error"]["details"][0]["path"], path, "{body}");
    }
    let unknown = json!({"from": "2026-08-31", "to": "2026-09-01", "reason": "x", "by": "me"});
    let refused = app
        .call(Method::POST, WITHDRAWN, &admin, Some(unknown))
        .await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert_eq!(page(&app, &admin).await["registry"]["withdrawn"], json!([]));
    app.stop().await;
}

#[tokio::test]
async fn only_the_admin_withdraws_and_only_where_an_archive_is_configured() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "ann").await;
    let body = json!({"from": "2026-08-31", "to": "2026-09-01", "reason": "x"});
    let refused = app
        .call(Method::POST, WITHDRAWN, &user, Some(body.clone()))
        .await;
    assert_eq!(refused.status, 403, "{}", refused.text);
    let unconfigured = app.call(Method::POST, WITHDRAWN, &admin, Some(body)).await;
    assert_eq!(unconfigured.status, 422, "{}", unconfigured.text);
    assert_eq!(unconfigured.body["error"]["code"], "unconfigured");
    app.stop().await;
}

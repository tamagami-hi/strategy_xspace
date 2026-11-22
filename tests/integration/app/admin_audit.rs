use crate::app::{ACCESS_EMAIL, ADMIN_PASSWORD, Auth, Reply, TestApp};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::db::audit::{self, AuditEvent};
use time::{Duration, OffsetDateTime};

#[path = "admin_audit_guards.rs"]
mod guards;
#[path = "admin_audit_names.rs"]
mod names;
#[path = "admin_audit_retention.rs"]
mod retention;

const AUDIT: &str = "/api/v1/admin/audit";

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

async fn get(app: &TestApp, admin: &Auth, query: &str) -> Reply {
    app.call(Method::GET, &format!("{AUDIT}{query}"), admin, None)
        .await
}

fn items(reply: &Reply) -> &[Value] {
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["items"].as_array().unwrap()
}

fn ids(reply: &Reply) -> Vec<i64> {
    items(reply)
        .iter()
        .map(|item| item["id"].as_i64().unwrap())
        .collect()
}

async fn append(app: &TestApp, at: OffsetDateTime) -> i64 {
    sqlx::query_scalar(
        "insert into audit_events (at, action) values ($1, 'fixture_audit') returning id",
    )
    .bind(at)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn audit_reads_existing_writer_fields_without_secrets_or_appending_an_event() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let actor = sqlx::query_scalar("select id from users where username = 'admin'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let at = app.clock.now() + Duration::milliseconds(123);
    let event = AuditEvent {
        actor_id: Some(actor),
        actor_username: Some("admin"),
        action: "fixture_audit",
        target_kind: Some("setting"),
        target_id: Some("max_builder_jobs".into()),
        access_email: Some("admin@example.com"),
        address: Some("2001:db8::9"),
        detail: Some(json!({"was": 2, "value": 1})),
    };
    let mut connection = app.pool.acquire().await.unwrap();
    audit::record(&mut connection, &event, at).await.unwrap();
    let id: i64 = sqlx::query_scalar("select max(id) from audit_events")
        .fetch_one(&mut *connection)
        .await
        .unwrap();
    audit::record(
        &mut connection,
        &AuditEvent {
            action: "fixture_audit",
            ..AuditEvent::default()
        },
        at,
    )
    .await
    .unwrap();
    let system_id: i64 = sqlx::query_scalar("select max(id) from audit_events")
        .fetch_one(&mut *connection)
        .await
        .unwrap();
    drop(connection);
    let before: i64 = sqlx::query_scalar("select count(*) from audit_events")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let reply = get(&app, &admin.without_csrf(), "?action=fixture_audit").await;
    assert_eq!(
        items(&reply),
        [
            json!({"id": system_id, "at_ts": at.unix_timestamp() * 1000 + 123,
                "actor_id": null, "actor_username": null, "action": "fixture_audit",
                "target_kind": null, "target_id": null, "target_name": null,
                "access_email": null, "address": null, "detail": null}),
            json!({"id": id, "at_ts": at.unix_timestamp() * 1000 + 123,
                "actor_id": actor, "actor_username": "admin", "action": "fixture_audit",
                "target_kind": "setting", "target_id": "max_builder_jobs",
                "target_name": null, "access_email": "admin@example.com", "address": "2001:db8::9",
                "detail": {"was": 2, "value": 1}}),
        ]
    );
    assert_eq!(reply.body["total"], 2);
    assert!(reply.body["next_cursor"].is_null());
    let hash: String =
        sqlx::query_scalar("select password_hash from users where username = 'admin'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let token = app.token("admin@example.com");
    let all = get(&app, &admin, "").await;
    assert_eq!(all.status, 200, "{}", all.text);
    for secret in [
        ADMIN_PASSWORD,
        hash.as_str(),
        admin.cookie.as_deref().unwrap(),
        admin.csrf.as_deref().unwrap(),
        token.as_str(),
    ] {
        assert!(
            !all.text.contains(secret),
            "audit response contained secret material"
        );
    }
    let after: i64 = sqlx::query_scalar("select count(*) from audit_events")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        after, before,
        "reading the audit log must not append an audit"
    );
    app.stop().await;
}

#[tokio::test]
async fn audit_id_keyset_skips_inserts_and_survives_removal_of_its_cursor_row() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let mut entered = Vec::new();
    for number in 0..6 {
        entered.push(append(&app, app.clock.now() - Duration::minutes(number / 2)).await);
    }
    let first = get(&app, &admin, "?action=fixture_audit&limit=2").await;
    assert_eq!(ids(&first), [entered[5], entered[4]]);
    assert_eq!(first.body["total"], 6);
    let cursor = first.body["next_cursor"].as_str().unwrap();
    assert_eq!(
        String::from_utf8(URL_SAFE_NO_PAD.decode(cursor).unwrap()).unwrap(),
        format!("audit_events:{}", entered[4])
    );
    let inserted = append(&app, app.clock.now() + Duration::seconds(1)).await;
    sqlx::query("delete from audit_events where id = $1")
        .bind(entered[4])
        .execute(&app.pool)
        .await
        .unwrap();
    let second = get(
        &app,
        &admin,
        &format!("?action=fixture_audit&limit=2&cursor={cursor}"),
    )
    .await;
    assert_eq!(ids(&second), [entered[3], entered[2]]);
    assert!(!ids(&second).contains(&inserted));
    assert_eq!(second.body["total"], 6);
    let cursor = second.body["next_cursor"].as_str().unwrap();
    let last = get(
        &app,
        &admin,
        &format!("?action=fixture_audit&limit=2&cursor={cursor}"),
    )
    .await;
    assert_eq!(ids(&last), [entered[1], entered[0]]);
    assert!(last.body["next_cursor"].is_null());
    let fresh = get(&app, &admin, "?action=fixture_audit&limit=1").await;
    assert_eq!(ids(&fresh), [inserted]);
    app.stop().await;
}

#[tokio::test]
async fn actor_filters_use_attempted_usernames_including_failed_sign_ins_with_no_actor_id() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "teammate").await;
    app.login(
        "teammate",
        "teammate's own password",
        "teammate@example.com",
    )
    .await;
    let failed = app
        .call(
            Method::POST,
            "/api/v1/auth/login",
            &Auth {
                address: Some("192.0.2.9".into()),
                ..user.clone()
            },
            Some(json!({"username": " TeamMate ", "password": "a wrong fixture password"})),
        )
        .await;
    assert_eq!(code(&failed), (401, Some("invalid_credentials")));
    app.call(
        Method::POST,
        "/api/v1/auth/login",
        &Auth::email("teammate@example.com"),
        Some(json!({"username": "teammate2", "password": "another wrong fixture password"})),
    )
    .await;
    let successful = get(&app, &admin, "?actor=%20TeamMate%20&action=sign_in").await;
    assert_eq!(items(&successful).len(), 2);
    assert_eq!(successful.body["total"], 2);
    assert!(
        items(&successful)
            .iter()
            .all(|item| item["actor_username"] == "teammate" && item["actor_id"].is_string())
    );
    let failures = get(&app, &admin, "?actor=teammate&action=sign_in_failed").await;
    assert_eq!(items(&failures).len(), 1);
    let failure = &items(&failures)[0];
    assert!(failure["actor_id"].is_null());
    assert_eq!(failure["actor_username"], "teammate");
    assert_eq!(failure["access_email"], ACCESS_EMAIL);
    assert_eq!(failure["address"], "192.0.2.9");
    let actor = get(&app, &admin, "?actor=teammate").await;
    assert_eq!(items(&actor).len(), 4);
    assert!(
        items(&actor)
            .iter()
            .all(|item| item["actor_username"] == "teammate")
    );
    for query in [
        "?actor=not-a-user",
        "?action=sign_in%25",
        "?actor=teammate%27%20OR%20true--",
        "?action=%27%20OR%20true--",
    ] {
        let empty = get(&app, &admin, query).await;
        assert_eq!(
            empty.body,
            json!({"items": [], "next_cursor": null, "total": 0}),
            "{}",
            empty.text
        );
    }
    app.stop().await;
}

#[tokio::test]
async fn audit_page_defaults_to_fifty_and_accepts_the_five_hundred_maximum() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    sqlx::query("insert into audit_events (at, action) select $1, 'fixture_audit' from generate_series(1, 60)")
        .bind(app.clock.now()).execute(&app.pool).await.unwrap();
    let first = get(&app, &admin, "?action=fixture_audit").await;
    assert_eq!(items(&first).len(), 50);
    assert_eq!(first.body["total"], 60);
    assert!(first.body["next_cursor"].is_string());
    let all = get(&app, &admin, "?action=fixture_audit&limit=500").await;
    assert_eq!(items(&all).len(), 60);
    assert_eq!(all.body["total"], 60);
    assert!(all.body["next_cursor"].is_null());
    app.stop().await;
}

#[tokio::test]
async fn audit_totals_count_only_matching_rows_and_are_unknown_from_ten_thousand() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    sqlx::query("insert into audit_events (at, action) select $1, 'fixture_audit' from generate_series(1, 9999)")
        .bind(app.clock.now()).execute(&app.pool).await.unwrap();
    let exact = get(&app, &admin, "?action=fixture_audit&limit=1").await;
    assert_eq!(exact.status, 200, "{}", exact.text);
    assert_eq!(exact.body["total"], 9999);
    append(&app, app.clock.now()).await;
    let unknown = get(&app, &admin, "?action=fixture_audit&limit=1").await;
    assert_eq!(unknown.status, 200, "{}", unknown.text);
    assert!(unknown.body["total"].is_null());
    assert_eq!(items(&unknown).len(), 1);
    app.stop().await;
}

use crate::app::{Auth, Reply, TestApp};
use crate::mcp::{reader, service_jwt};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::queue::CLAIM_LOCK;
use std::time::Duration;
use uuid::Uuid;

const CLIENTS: &str = "/api/v1/admin/mcp-clients";
const HELD: Duration = Duration::from_millis(500);

async fn add(app: &TestApp, admin: &Auth, body: Value) -> Reply {
    app.call(Method::POST, CLIENTS, admin, Some(body)).await
}

async fn set(app: &TestApp, admin: &Auth, key: &str, value: Value) {
    let path = format!("/api/v1/admin/settings/{key}");
    let reply = app
        .call(Method::PUT, &path, admin, Some(json!({"value": value})))
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
}

async fn events(app: &TestApp, action: &str) -> Vec<(String, Value)> {
    sqlx::query_as::<_, (String, sqlx::types::Json<Value>)>(
        "select target_id, detail from audit_events where action = $1 order by id",
    )
    .bind(action)
    .fetch_all(&app.pool)
    .await
    .unwrap()
    .into_iter()
    .map(|(target, detail)| (target, detail.0))
    .collect()
}

async fn mcp_status(app: &TestApp, client_id: &str) -> (u16, Value) {
    let reply = reqwest::Client::new()
        .post(app.url("/api/mcp"))
        .header("cf-access-jwt-assertion", service_jwt(app, client_id))
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"}}}),
        )
        .send()
        .await
        .unwrap();
    let status = reply.status().as_u16();
    let body = reply.json().await.unwrap_or(Value::Null);
    (status, body)
}

fn new_one(name: &str, user: Uuid, client_id: &str) -> Value {
    json!({"name": name, "user_id": user, "client_id": client_id})
}

#[tokio::test]
async fn the_admin_adds_lists_and_revokes_a_connection_and_each_is_audited() {
    let app = TestApp::start().await;
    let (_, ann) = reader(&app, "ann").await;
    let admin = app.admin().await;
    let listed = app.call(Method::GET, CLIENTS, &admin, None).await;
    assert_eq!(listed.status, 200, "{}", listed.text);
    assert_eq!(listed.body["configured"], true);
    assert_eq!(listed.body["enabled"], false);
    assert!(listed.body["most"].is_null());
    assert_eq!(listed.body["active"], 0);
    assert_eq!(listed.body["items"], json!([]));
    let added = add(&app, &admin, new_one(" Laptop ", ann, " 0123abcd.access ")).await;
    assert_eq!(added.status, 201, "{}", added.text);
    let item = added.body.clone();
    assert_eq!(item["name"], "Laptop");
    assert_eq!(item["client_id"], "0123abcd.access");
    assert_eq!(item["user"]["username"], "ann");
    assert_eq!(item["created_by"]["username"], "admin");
    assert!(item["last_used_ts"].is_null() && item["revoked_ts"].is_null());
    assert_eq!(item["calls_24h"], 0);
    let id = item["id"].as_str().unwrap().to_string();
    let detail = json!({"name": "Laptop", "user": {"id": ann, "username": "ann"},
        "client_id": "0123abcd.access"});
    assert_eq!(
        events(&app, "mcp_client_added").await,
        [(id.clone(), detail.clone())]
    );
    set(&app, &admin, "mcp_enabled", json!(true)).await;
    assert_eq!(mcp_status(&app, "0123abcd.access").await.0, 200);
    let listed = app.call(Method::GET, CLIENTS, &admin, None).await;
    assert_eq!(listed.body["enabled"], true);
    assert_eq!(listed.body["active"], 1);
    assert_eq!(listed.body["total"], 1);
    let shown = &listed.body["items"][0];
    assert_eq!(shown["id"], json!(id));
    assert!(shown["last_used_ts"].is_number(), "{shown}");
    assert_eq!(shown["last_address"], "127.0.0.1");
    let revoke = format!("{CLIENTS}/{id}/revoke");
    let revoked = app.call(Method::POST, &revoke, &admin, None).await;
    assert_eq!(revoked.status, 204, "{}", revoked.text);
    let again = app.call(Method::POST, &revoke, &admin, None).await;
    assert_eq!(again.status, 204, "{}", again.text);
    assert_eq!(
        events(&app, "mcp_client_revoked").await,
        [(id.clone(), detail)]
    );
    let (status, body) = mcp_status(&app, "0123abcd.access").await;
    assert_eq!(status, 403);
    assert_eq!(body["error"]["code"], "mcp_unknown_client");
    let unknown = format!("{CLIENTS}/{}/revoke", Uuid::now_v7());
    let missing = app.call(Method::POST, &unknown, &admin, None).await;
    assert_eq!(missing.status, 404, "{}", missing.text);
    let listed = app.call(Method::GET, CLIENTS, &admin, None).await;
    assert_eq!(listed.body["active"], 0);
    assert!(listed.body["items"][0]["revoked_ts"].is_number());
    let readded = add(&app, &admin, new_one("Laptop", ann, "0123abcd.access")).await;
    assert_eq!(readded.status, 201, "{}", readded.text);
    app.stop().await;
}

#[tokio::test]
async fn each_refusal_names_its_field_and_a_secret_is_written_nowhere() {
    let app = TestApp::start().await;
    let (_, ann) = reader(&app, "ann").await;
    let admin = app.admin().await;
    let secret = "a".repeat(64);
    let cases = [
        (new_one("", ann, "x.access"), "name"),
        (new_one(&"n".repeat(61), ann, "x.access"), "name"),
        (new_one("Laptop", ann, "  "), "client_id"),
        (new_one("Laptop", ann, "has space"), "client_id"),
        (new_one("Laptop", ann, &"c".repeat(201)), "client_id"),
        (new_one("Laptop", ann, &secret), "client_id"),
        (new_one("Laptop", ann, "cfast_abc"), "client_id"),
    ];
    for (body, field) in cases {
        let refused = add(&app, &admin, body).await;
        assert_eq!(refused.status, 400, "{}", refused.text);
        assert_eq!(refused.body["error"]["code"], "validation_failed");
        assert_eq!(
            refused.body["error"]["details"][0]["path"], field,
            "{}",
            refused.text
        );
    }
    let refused = add(&app, &admin, new_one("Laptop", ann, &secret)).await;
    let words = refused.body["error"]["details"][0].to_string();
    assert!(words.contains("paste its Client ID"), "{words}");
    let anywhere: i64 = sqlx::query_scalar(
        "select (select count(*) from mcp_clients where client_id like '%aaaa%') \
         + (select count(*) from audit_events where detail::text like '%aaaa%')",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(anywhere, 0);
    let nobody = add(&app, &admin, new_one("Laptop", Uuid::now_v7(), "x.access")).await;
    assert_eq!(nobody.status, 404, "{}", nobody.text);
    let first = add(&app, &admin, new_one("Laptop", ann, "x.access")).await;
    assert_eq!(first.status, 201, "{}", first.text);
    for body in [
        new_one("Laptop", ann, "y.access"),
        new_one("Desktop", ann, "x.access"),
    ] {
        let taken = add(&app, &admin, body).await;
        assert_eq!(taken.status, 409, "{}", taken.text);
        assert_eq!(taken.body["error"]["code"], "conflict");
    }
    app.stop().await;
}

#[tokio::test]
async fn adds_at_once_against_a_limit_of_one_let_exactly_one_through() {
    let app = TestApp::start().await;
    let (_, ann) = reader(&app, "ann").await;
    let admin = app.admin().await;
    set(&app, &admin, "mcp_max_clients", json!(1)).await;
    let one = |index: u32| new_one(&format!("Laptop {index}"), ann, &format!("{index}.access"));
    let replies = tokio::join!(
        add(&app, &admin, one(0)),
        add(&app, &admin, one(1)),
        add(&app, &admin, one(2)),
        add(&app, &admin, one(3)),
        add(&app, &admin, one(4)),
        add(&app, &admin, one(5)),
        add(&app, &admin, one(6)),
        add(&app, &admin, one(7)),
    );
    let replies = [
        replies.0, replies.1, replies.2, replies.3, replies.4, replies.5, replies.6, replies.7,
    ];
    let added = replies.iter().filter(|reply| reply.status == 201).count();
    assert_eq!(added, 1);
    for reply in replies.iter().filter(|reply| reply.status != 201) {
        assert_eq!(reply.status, 409, "{}", reply.text);
        assert_eq!(reply.body["error"]["code"], "limit_reached");
    }
    let listed = app.call(Method::GET, CLIENTS, &admin, None).await;
    assert_eq!(listed.body["most"], 1);
    assert_eq!(listed.body["active"], 1);
    app.stop().await;
}

#[tokio::test]
async fn an_add_waits_for_the_settings_lock_and_counts_what_landed_meanwhile() {
    let app = TestApp::start().await;
    let (_, ann) = reader(&app, "ann").await;
    let admin = app.admin().await;
    set(&app, &admin, "mcp_max_clients", json!(1)).await;
    let mut holder = app.pool.begin().await.unwrap();
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(CLAIM_LOCK)
        .execute(&mut *holder)
        .await
        .unwrap();
    sqlx::query(
        "insert into mcp_clients (id, name, user_id, client_id, created_by, created_at) \
         values ($1, 'Desktop', $2, 'first.access', $2, now())",
    )
    .bind(Uuid::now_v7())
    .bind(ann)
    .execute(&mut *holder)
    .await
    .unwrap();
    let landing = async {
        tokio::time::sleep(HELD).await;
        holder.commit().await.unwrap();
    };
    let second = add(&app, &admin, new_one("Laptop", ann, "second.access"));
    let (reply, ()) = tokio::join!(second, landing);
    assert_eq!(reply.status, 409, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "limit_reached");
    app.stop().await;
}

#[tokio::test]
async fn a_user_is_forbidden_on_all_three() {
    let app = TestApp::start().await;
    let (ann_auth, ann) = reader(&app, "ann").await;
    let revoke = format!("{CLIENTS}/{}/revoke", Uuid::now_v7());
    for (method, path, body) in [
        (Method::GET, CLIENTS.to_string(), None),
        (
            Method::POST,
            CLIENTS.to_string(),
            Some(new_one("Laptop", ann, "x.access")),
        ),
        (Method::POST, revoke, None),
    ] {
        let refused = app.call(method, &path, &ann_auth, body).await;
        assert_eq!(refused.status, 403, "{path}: {}", refused.text);
        assert_eq!(refused.body["error"]["code"], "forbidden");
    }
    app.stop().await;
}

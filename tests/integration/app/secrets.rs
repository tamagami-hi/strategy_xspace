use crate::app::{ACCESS_EMAIL, ADMIN_PASSWORD, ADMIN_USERNAME, base_vars, session_cookie};
use crate::db::TestDatabase;
use crate::keys::{Jwks, other_pair, sign};
use crate::mcp::{CLIENT_ID, enable, register, service_token, user_id};
use crate::process::{Service, free_address};
use serde_json::{Value, json};
use std::net::SocketAddr;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const NEW_PASSWORD: &str = "the admin's next password";
const WRONG_PASSWORD: &str = "a password typed wrong";
const SERVICE_SECRET: &str = "the service token's secret, 64 characters long, never logged";

struct Script {
    addr: SocketAddr,
    jwks: Jwks,
    http: reqwest::Client,
    jwts: Vec<String>,
}

impl Script {
    async fn send(
        &mut self,
        path: &str,
        body: Option<Value>,
        session: Option<(&str, &str)>,
    ) -> reqwest::Response {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let jwt = self.jwks.token(ACCESS_EMAIL, now);
        self.jwts.push(jwt.clone());
        let url = format!("http://{}{path}", self.addr);
        let mut request = match body {
            Some(body) => self.http.post(url).json(&body),
            None => self.http.get(url),
        };
        request = request.header("cf-access-jwt-assertion", jwt);
        if let Some((cookie, csrf)) = session {
            request = request
                .header("cookie", format!("ssp_session={cookie}"))
                .header("x-ssp-csrf", csrf);
        }
        request.send().await.unwrap()
    }
}

async fn rows(pool: &sqlx::PgPool) -> Vec<String> {
    let mut texts: Vec<String> =
        sqlx::query_scalar("select row_to_json(a)::text from audit_events a")
            .fetch_all(pool)
            .await
            .unwrap();
    texts.extend(
        sqlx::query_scalar::<_, String>("select row_to_json(l)::text from login_attempts l")
            .fetch_all(pool)
            .await
            .unwrap(),
    );
    texts.extend(
        sqlx::query_scalar::<_, String>(
            "select concat_ws(' ', access_email, user_agent, address, encode(id_hash, 'escape')) \
             from sessions",
        )
        .fetch_all(pool)
        .await
        .unwrap(),
    );
    texts
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_log_line_or_row_holds_a_password_a_hash_a_token_or_a_jwt() {
    let database = TestDatabase::empty().await;
    let jwks = Jwks::start().await;
    let data = tempfile::tempdir().unwrap();
    let addr = free_address();
    let mut vars: Vec<(&str, String)> =
        base_vars(&database.url, &jwks, data.path().to_str().unwrap())
            .into_iter()
            .collect();
    vars.push(("SSP_HTTP_ADDR", addr.to_string()));
    vars.push(("SSP_HOME", data.path().display().to_string()));
    let mut app = Service::start(BINARY, &vars);
    app.wait_for_line("serving the dashboard from");
    let mut script = Script {
        addr,
        jwks,
        http: reqwest::Client::new(),
        jwts: Vec::new(),
    };
    let login = json!({"username": ADMIN_USERNAME, "password": ADMIN_PASSWORD});
    let reply = script.send("/api/v1/auth/login", Some(login), None).await;
    assert_eq!(reply.status(), 200);
    let cookie = session_cookie(reply.headers()).unwrap();
    let csrf = reply.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    let session = Some((cookie.as_str(), csrf.as_str()));
    assert_eq!(
        script.send("/api/v1/auth/me", None, session).await.status(),
        200
    );
    let wrong = json!({"username": ADMIN_USERNAME, "password": WRONG_PASSWORD});
    assert_eq!(
        script
            .send("/api/v1/auth/login", Some(wrong), None)
            .await
            .status(),
        401
    );
    let change = json!({"current_password": ADMIN_PASSWORD, "new_password": NEW_PASSWORD});
    let changed = script
        .send("/api/v1/auth/change-password", Some(change), session)
        .await;
    assert_eq!(changed.status(), 204);
    let setup = sqlx::postgres::PgPoolOptions::new()
        .connect(&database.url)
        .await
        .unwrap();
    let admin_id = user_id(&setup, ADMIN_USERNAME).await;
    register(&setup, admin_id, "Laptop", CLIENT_ID).await;
    enable(&setup, true).await;
    setup.close().await;
    let service = service_token(
        &script.jwks,
        CLIENT_ID,
        time::OffsetDateTime::now_utc().unix_timestamp(),
    );
    let called = script
        .http
        .post(format!("http://{addr}/api/mcp"))
        .header("cf-access-jwt-assertion", &service)
        .header("cf-access-client-id", CLIENT_ID)
        .header("cf-access-client-secret", SERVICE_SECRET)
        .header("authorization", format!("Bearer {SERVICE_SECRET}"))
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "market_status", "arguments": {}}}))
        .send()
        .await
        .unwrap();
    assert_eq!(called.status(), 200);
    assert!(called.text().await.unwrap().contains("result"));
    script.jwts.push(service);
    assert_eq!(
        script
            .send("/api/v1/auth/logout", Some(json!({})), session)
            .await
            .status(),
        204
    );
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect(&database.url)
        .await
        .unwrap();
    let hash: String = sqlx::query_scalar("select password_hash from users")
        .fetch_one(&pool)
        .await
        .unwrap();
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let forged = sign(
        "team-key-1",
        other_pair(),
        &script.jwks.claims(ACCESS_EMAIL, now),
    );
    let marker = script
        .http
        .get(format!("http://{addr}/api/v1/auth/identity"))
        .header("cf-access-jwt-assertion", forged)
        .send()
        .await
        .unwrap();
    assert_eq!(marker.status(), 401);
    let lines = app.wait_for_line("an Access JWT was refused").to_vec();
    assert!(app.terminate().success());
    assert!(
        lines
            .iter()
            .any(|line| line.contains("admin account seeded")),
        "{lines:?}"
    );
    let stored = rows(&pool).await;
    assert!(stored.len() >= 8, "{stored:?}");
    let mut secrets = vec![
        ADMIN_PASSWORD.to_string(),
        NEW_PASSWORD.to_string(),
        WRONG_PASSWORD.to_string(),
        cookie.clone(),
        csrf.clone(),
        hash.clone(),
        hash.rsplit('$').next().unwrap().to_string(),
        SERVICE_SECRET.to_string(),
    ];
    secrets.extend(script.jwts.iter().cloned());
    for secret in &secrets {
        for line in lines.iter().chain(&stored) {
            assert!(!line.contains(secret.as_str()), "{secret:?} in {line:?}");
        }
    }
    database.drop(Some(pool)).await;
}

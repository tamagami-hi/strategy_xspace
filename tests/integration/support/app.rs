use crate::db::TestDatabase;
use crate::keys::{AUDIENCE, Jwks};
use crate::mcp::MCP_AUDIENCE;
use reqwest::Method;
use reqwest::header::HeaderMap;
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use ssp_app::clock::Clock;
use ssp_app::config::AppConfig;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

pub const ADMIN_USERNAME: &str = "admin";
pub const ADMIN_PASSWORD: &str = "the admin's password";
pub const ACCESS_EMAIL: &str = "admin@example.com";
pub const START: OffsetDateTime = datetime!(2026-10-31 18:00:00 +05:30);
pub const JOB_TICK: std::time::Duration = std::time::Duration::from_millis(200);

pub struct TestClock(Mutex<OffsetDateTime>);

impl TestClock {
    pub fn at(start: OffsetDateTime) -> Arc<Self> {
        Arc::new(Self(Mutex::new(start)))
    }

    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }

    pub fn now_unix(&self) -> i64 {
        self.now().unix_timestamp()
    }

    pub fn now_at(&self, offset: Duration) -> OffsetDateTime {
        self.now() + offset
    }
}

impl Clock for TestClock {
    fn now(&self) -> OffsetDateTime {
        *self.0.lock().unwrap()
    }
}

pub struct TestApp {
    pub addr: SocketAddr,
    pub clock: Arc<TestClock>,
    pub jwks: Jwks,
    pub pool: PgPool,
    _data: tempfile::TempDir,
    database: TestDatabase,
    stop: oneshot::Sender<()>,
    server: JoinHandle<anyhow::Result<()>>,
    http: reqwest::Client,
}

#[derive(Debug, Clone, Default)]
pub struct Auth {
    pub email: Option<String>,
    pub cookie: Option<String>,
    pub csrf: Option<String>,
    pub address: Option<String>,
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Value,
    pub text: String,
    pub headers: HeaderMap,
}

impl Auth {
    pub fn email(email: &str) -> Self {
        Self {
            email: Some(email.to_string()),
            ..Self::default()
        }
    }

    pub fn without_csrf(&self) -> Self {
        Self {
            csrf: None,
            ..self.clone()
        }
    }

    pub fn as_email(&self, email: &str) -> Self {
        Self {
            email: Some(email.to_string()),
            ..self.clone()
        }
    }
}

pub fn base_vars(database_url: &str, jwks: &Jwks, data: &str) -> HashMap<&'static str, String> {
    HashMap::from([
        ("SSP_DATABASE_URL", database_url.to_string()),
        ("SSP_APP_DATA_DIR", data.to_string()),
        ("SSP_ACCESS_TEAM_DOMAIN", jwks.team_domain.clone()),
        ("SSP_ACCESS_AUD", AUDIENCE.to_string()),
        ("SSP_MCP_ACCESS_AUD", MCP_AUDIENCE.to_string()),
        ("SSP_ADMIN_USERNAME", ADMIN_USERNAME.to_string()),
        ("SSP_ADMIN_PASSWORD", ADMIN_PASSWORD.to_string()),
    ])
}

impl TestApp {
    pub async fn start() -> Self {
        Self::start_with(&[]).await
    }

    pub async fn start_with(changes: &[(&'static str, Option<&str>)]) -> Self {
        Self::start_at(START, changes).await
    }

    pub async fn start_at(at: OffsetDateTime, changes: &[(&'static str, Option<&str>)]) -> Self {
        Self::launch(at, changes, None, None).await
    }

    pub async fn start_held(at: OffsetDateTime, changes: &[(&'static str, Option<&str>)]) -> Self {
        Self::launch(at, changes, None, Some(HELD)).await
    }

    pub async fn start_after(sql: &str, changes: &[(&'static str, Option<&str>)]) -> Self {
        Self::launch(START, changes, None, Some(sql)).await
    }

    pub async fn start_after_at(
        at: OffsetDateTime,
        sql: &str,
        changes: &[(&'static str, Option<&str>)],
    ) -> Self {
        Self::launch(at, changes, None, Some(sql)).await
    }

    pub async fn start_with_feed(role: &str, password: &str) -> Self {
        Self::launch(START, &[], Some((role, password)), None).await
    }

    async fn launch(
        at: OffsetDateTime,
        changes: &[(&'static str, Option<&str>)],
        feed: Option<(&str, &str)>,
        before: Option<&str>,
    ) -> Self {
        let database = TestDatabase::empty().await;
        if let Some(sql) = before {
            entered_before(&database.url, sql).await;
        }
        let jwks = Jwks::start().await;
        let data = tempfile::tempdir().unwrap();
        let mut vars = base_vars(&database.url, &jwks, data.path().to_str().unwrap());
        if let Some((role, password)) = feed {
            let url = feed_url(&database.url, role, password);
            vars.insert("SSP_FEED_DATABASE_URL", url);
        }
        for (name, value) in changes {
            match value {
                Some(value) => vars.insert(name, value.to_string()),
                None => vars.remove(name),
            };
        }
        let config = AppConfig::from_lookup(|name| vars.get(name).cloned()).unwrap();
        let clock = TestClock::at(at);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let runtime = ssp_app::Runtime {
            clock: clock.clone(),
            job_tick: JOB_TICK,
        };
        let server = tokio::spawn(ssp_app::run_with(
            config,
            listener,
            async move {
                stopped.await.ok();
            },
            runtime,
        ));
        let app = Self {
            addr,
            clock,
            jwks,
            pool: PgPoolOptions::new()
                .max_connections(2)
                .connect_lazy(&database.url)
                .unwrap(),
            _data: data,
            database,
            stop,
            server,
            http: reqwest::Client::new(),
        };
        app.wait_until_serving().await;
        app
    }

    async fn wait_until_serving(&self) {
        for _ in 0..200 {
            if self.http.get(self.url("/health")).send().await.is_ok() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("ssp-app did not start serving on {}", self.addr);
    }

    pub fn data_path(&self) -> &std::path::Path {
        self._data.path()
    }

    pub fn database_url(&self) -> &str {
        &self.database.url
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    pub fn token(&self, email: &str) -> String {
        self.jwks.token(email, self.clock.now().unix_timestamp())
    }

    fn signed(&self, method: Method, path: &str, auth: &Auth) -> reqwest::RequestBuilder {
        let mut request = self.http.request(method, self.url(path));
        if let Some(email) = &auth.email {
            request = request.header("cf-access-jwt-assertion", self.token(email));
        }
        if let Some(cookie) = &auth.cookie {
            request = request.header("cookie", format!("ssp_session={cookie}"));
        }
        if let Some(csrf) = &auth.csrf {
            request = request.header("x-ssp-csrf", csrf);
        }
        if let Some(address) = &auth.address {
            request = request.header("cf-connecting-ip", address);
        }
        request
    }

    pub async fn call(
        &self,
        method: Method,
        path: &str,
        auth: &Auth,
        body: Option<Value>,
    ) -> Reply {
        let mut request = self.signed(method, path, auth);
        if let Some(body) = body {
            request = request.json(&body);
        }
        self.send(request).await
    }

    pub async fn status(&self, method: Method, path: &str, auth: &Auth, body: Value) -> u16 {
        let request = self.signed(method, path, auth).json(&body);
        request.send().await.unwrap().status().as_u16()
    }

    pub async fn bytes(&self, path: &str, auth: &Auth) -> (u16, HeaderMap, Vec<u8>) {
        let response = self.signed(Method::GET, path, auth).send().await.unwrap();
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = response.bytes().await.unwrap().to_vec();
        (status, headers, body)
    }

    pub async fn accepting(
        &self,
        path: &str,
        auth: &Auth,
        encoding: &str,
    ) -> (u16, HeaderMap, Vec<u8>) {
        let request = self.signed(Method::GET, path, auth);
        let response = request
            .header("accept-encoding", encoding)
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        if headers
            .get("content-type")
            .is_some_and(|kind| kind == "text/event-stream")
        {
            return (status, headers, Vec::new());
        }
        let body = response.bytes().await.unwrap().to_vec();
        (status, headers, body)
    }

    pub async fn http_with_jwt(&self, method: Method, path: &str, jwt: &str, auth: &Auth) -> Reply {
        let body = (method != Method::GET).then(|| serde_json::json!({}));
        let mut request = self
            .http
            .request(method, self.url(path))
            .header("cf-access-jwt-assertion", jwt);
        if let Some(cookie) = &auth.cookie {
            request = request.header("cookie", format!("ssp_session={cookie}"));
        }
        if let Some(csrf) = &auth.csrf {
            request = request.header("x-ssp-csrf", csrf);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        self.send(request).await
    }

    pub async fn send(&self, request: reqwest::RequestBuilder) -> Reply {
        let response = request.send().await.unwrap();
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let text = response.text().await.unwrap();
        let body = serde_json::from_str(&text).unwrap_or(Value::Null);
        Reply {
            status,
            body,
            text,
            headers,
        }
    }

    pub async fn login(&self, username: &str, password: &str, email: &str) -> Auth {
        let body = serde_json::json!({"username": username, "password": password});
        let reply = self
            .call(
                Method::POST,
                "/api/v1/auth/login",
                &Auth::email(email),
                Some(body),
            )
            .await;
        assert_eq!(reply.status, 200, "login of {username}: {}", reply.text);
        Auth {
            email: Some(email.to_string()),
            cookie: Some(session_cookie(&reply.headers).unwrap()),
            csrf: Some(reply.body["csrf_token"].as_str().unwrap().to_string()),
            address: None,
        }
    }

    pub async fn admin(&self) -> Auth {
        self.login(ADMIN_USERNAME, ADMIN_PASSWORD, ACCESS_EMAIL)
            .await
    }

    pub async fn create_user(&self, admin: &Auth, username: &str) -> (Value, String) {
        let body = serde_json::json!({"username": username});
        let reply = self
            .call(Method::POST, "/api/v1/admin/users", admin, Some(body))
            .await;
        assert_eq!(reply.status, 201, "{}", reply.text);
        let password = reply.body["one_time_password"]
            .as_str()
            .unwrap()
            .to_string();
        (reply.body["user"].clone(), password)
    }

    pub async fn user(&self, admin: &Auth, username: &str) -> Auth {
        let (_, one_time) = self.create_user(admin, username).await;
        let first = self.login(username, &one_time, ACCESS_EMAIL).await;
        let password = format!("{username}'s own password");
        let change = serde_json::json!({"current_password": one_time, "new_password": password});
        let reply = self
            .call(
                Method::POST,
                "/api/v1/auth/change-password",
                &first,
                Some(change),
            )
            .await;
        assert_eq!(reply.status, 204, "{}", reply.text);
        first
    }

    pub async fn stop(self) {
        let (database, pool) = self.stop_serving().await;
        database.drop(Some(pool)).await;
    }

    pub async fn stop_serving(self) -> (TestDatabase, PgPool) {
        self.stop.send(()).unwrap();
        self.server.await.unwrap().unwrap();
        (self.database, self.pool)
    }
}

const HELD: &str = "insert into settings (key, value) values ('market_hours_hold', 'true')";

async fn entered_before(url: &str, sql: &str) {
    let pool = ssp_app::db::connect_and_migrate(url).await.unwrap();
    let entered = sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string()));
    entered.execute(&pool).await.unwrap();
    pool.close().await;
}

pub fn feed_url(database_url: &str, role: &str, password: &str) -> String {
    let (scheme, rest) = database_url.split_once("://").unwrap();
    let (_, place) = rest.rsplit_once('@').unwrap();
    let password = password.replace('\'', "%27").replace(' ', "%20");
    format!("{scheme}://{role}:{password}@{place}")
}

pub fn session_cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|value| value.strip_prefix("ssp_session="))
        .and_then(|rest| rest.split(';').next())
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

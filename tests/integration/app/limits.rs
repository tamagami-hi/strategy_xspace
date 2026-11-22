use crate::app::{Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::json;
use time::Duration;

mod admission;
mod automatic;
mod files;
mod requests;
mod streams;
pub mod support;

async fn request(app: &TestApp, auth: &Auth) -> Reply {
    app.call(Method::GET, "/api/v1/auth/identity", auth, None)
        .await
}

fn limited(reply: &Reply) {
    assert_eq!(reply.status, 429, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "rate_limited");
    assert_eq!(reply.headers["retry-after"], "1");
    assert!(reply.body["error"]["message"].is_string());
    assert!(reply.body["error"].get("request_id").is_none());
}

async fn exhaust(app: &TestApp, auth: &Auth) {
    for index in 0..40 {
        let reply = request(app, auth).await;
        assert_eq!(reply.status, 200, "request {index}: {}", reply.text);
        assert_eq!(reply.body, json!({"access_email": auth.email}));
    }
    limited(&request(app, auth).await);
}

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub access_id: String,
    pub access_secret: String,
    pub body: Value,
}

#[derive(Clone, Default)]
struct Held {
    answers: Arc<Mutex<VecDeque<(u16, String)>>>,
    asked: Arc<Mutex<Vec<Asked>>>,
}

pub struct TokenService {
    pub addr: SocketAddr,
    held: Held,
}

pub fn grant(token: &str) -> (u16, String) {
    let body = json!({"broker": "kite", "client_id": "MU0001", "access_token": token});
    (200, body.to_string())
}

pub fn refusal(status: u16, error: &str) -> (u16, String) {
    (status, json!({"error": error}).to_string())
}

async fn answer(State(held): State<Held>, headers: HeaderMap, body: Bytes) -> Response {
    let named = |name: &str| {
        let value = headers.get(name).and_then(|value| value.to_str().ok());
        value.unwrap_or_default().to_string()
    };
    held.asked.lock().unwrap().push(Asked {
        access_id: named("cf-access-client-id"),
        access_secret: named("cf-access-client-secret"),
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    });
    let next = held.answers.lock().unwrap().pop_front();
    let (status, body) = next.unwrap_or_else(|| refusal(500, "nothing left to answer"));
    let status = StatusCode::from_u16(status).unwrap();
    match status.is_redirection() {
        true => (status, [("location", body)], "").into_response(),
        false => (status, body).into_response(),
    }
}

impl TokenService {
    pub async fn answering(answers: impl IntoIterator<Item = (u16, String)>) -> Self {
        let held = Held::default();
        held.answers.lock().unwrap().extend(answers);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new().fallback(any(answer)).with_state(held.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        Self { addr, held }
    }

    pub fn url(&self) -> String {
        format!("http://{}/api/v1/token", self.addr)
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.held.asked.lock().unwrap().clone()
    }
}

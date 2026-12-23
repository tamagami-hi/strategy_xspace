use crate::http::get_with;
use crate::keys::{AUDIENCE, FEED_AUDIENCE, Jwks, jwk, other_pair, sign, team_pair};
use crate::process::{Service, free_address};
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode};
use serde_json::{Value, json};
use ssp_feed::config::{AccessMode, FeedConfig};
use ssp_feed::gate::{Gate, JWT_HEADER};
use ssp_feed::http::{FeedState, router};
use ssp_feed::limits::{Limits, TARGETS};
use ssp_feed::stream_channel::{STREAM_TARGETS, Streams};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use time::OffsetDateTime;
use tokio::task::spawn_blocking;
use tower::ServiceExt;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-feed");
const CONSUMER: &str = "charts-app.example";
const SECRET: &str = "the-service-token-secret";
const DAYS: &str = "/api/feed/v1/days?source=index:NIFTY&from=2026-08-27&to=2026-09-01";
const KID: &str = "team-key-1";

fn archive() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive")
}

fn config_of(jwks: &Jwks) -> FeedConfig {
    FeedConfig::from_lookup(|name| match name {
        "SSP_ACCESS_TEAM_DOMAIN" => Some(jwks.team_domain.clone()),
        "SSP_ACCESS_AUD" => Some(AUDIENCE.to_string()),
        "SSP_FEED_ACCESS_AUD" => Some(FEED_AUDIENCE.to_string()),
        "SSP_ARCHIVE_DIR" => Some(archive().display().to_string()),
        _ => None,
    })
    .unwrap()
}

fn state_of(config: &FeedConfig) -> FeedState {
    FeedState {
        configured: true,
        gate: Arc::new(Gate::from_mode(&config.access).unwrap()),
        limits: Arc::new(Limits::new(TARGETS)),
        feed: Arc::new(RwLock::new(ssp_feed::feed_of(config).unwrap())),
        tables: Arc::default(),
        listing: Arc::default(),
        streams: Streams::new(STREAM_TARGETS),
        pool: None,
        candles: None,
        lists: Default::default(),
    }
}

fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

fn service_claims(jwks: &Jwks, now: i64) -> Value {
    json!({
        "aud": [FEED_AUDIENCE], "iss": jwks.team_domain, "common_name": CONSUMER,
        "exp": now + 3600, "iat": now - 5, "nbf": now - 5, "type": "app",
    })
}

fn signed(claims: &Value) -> String {
    sign(KID, team_pair(), claims)
}

async fn asked(state: &FeedState, headers: &[(&str, &str)]) -> (StatusCode, Value) {
    let mut request = Request::get(DAYS);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let answer = router(state.clone())
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = answer.status();
    let bytes = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

fn assert_refused((status, body): &(StatusCode, Value), case: &str) {
    assert_eq!(*status, StatusCode::UNAUTHORIZED, "{case}: {body}");
    assert_eq!(body["error"]["code"], "access_required", "{case}");
}

#[tokio::test]
async fn a_token_for_the_feed_is_served_after_one_read_of_the_teams_keys() {
    let jwks = Jwks::start().await;
    let state = state_of(&config_of(&jwks));
    let token = signed(&service_claims(&jwks, now()));
    for _ in 0..2 {
        let (status, body) = asked(&state, &[(JWT_HEADER, &token)]).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["meta"]["source"], "archive");
    }
    assert_eq!(jwks.hits(), 1);
}

#[tokio::test]
async fn the_header_is_cloudflares_and_a_token_under_any_other_is_refused() {
    assert_eq!(JWT_HEADER, "cf-access-jwt-assertion");
    let jwks = Jwks::start().await;
    let state = state_of(&config_of(&jwks));
    let token = signed(&service_claims(&jwks, now()));
    let bearer = format!("Bearer {token}");
    for headers in [
        vec![],
        vec![("authorization", bearer.as_str())],
        vec![("cf-access-token", token.as_str())],
        vec![("cookie", token.as_str())],
    ] {
        assert_refused(&asked(&state, &headers).await, &format!("{headers:?}"));
    }
    assert_eq!(jwks.hits(), 0);
}

#[tokio::test]
async fn the_dashboards_token_and_every_bad_token_are_refused() {
    let jwks = Jwks::start().await;
    let state = state_of(&config_of(&jwks));
    let now = now();
    let good = service_claims(&jwks, now);
    let with = |field: &str, value: Value| {
        let mut claims = good.clone();
        claims[field] = value;
        claims
    };
    let mut nameless = good.clone();
    nameless.as_object_mut().unwrap().remove("common_name");
    let mut dashboards = jwks.claims("operator@example.com", now);
    dashboards["common_name"] = json!(CONSUMER);
    for (case, token) in [
        (
            "the dashboard's token",
            jwks.token("operator@example.com", now),
        ),
        ("the dashboard's audience", signed(&dashboards)),
        (
            "a wrong audience",
            signed(&with("aud", json!(["someone-else"]))),
        ),
        ("expired", signed(&with("exp", json!(now - 3600)))),
        ("not yet valid", signed(&with("nbf", json!(now + 3600)))),
        (
            "a wrong issuer",
            signed(&with("iss", json!("https://other.example"))),
        ),
        ("no common name", signed(&nameless)),
        ("forged", sign(KID, other_pair(), &good)),
        ("an unknown key", sign("team-key-9", team_pair(), &good)),
        ("not a token", "nothing".to_string()),
    ] {
        assert_refused(&asked(&state, &[(JWT_HEADER, &token)]).await, case);
    }
}

#[tokio::test]
async fn with_no_access_settings_the_gate_is_closed() {
    let jwks = Jwks::start().await;
    let mut config = config_of(&jwks);
    config.access = AccessMode::Required(None);
    let state = state_of(&config);
    let token = signed(&service_claims(&jwks, now()));
    assert_refused(&asked(&state, &[(JWT_HEADER, &token)]).await, "closed");
    assert_eq!(jwks.hits(), 0);
}

fn holding(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(JWT_HEADER, HeaderValue::from_str(token).unwrap());
    headers
}

#[tokio::test]
async fn keys_are_refetched_for_an_unknown_kid_and_not_more_than_once_a_minute() {
    let jwks = Jwks::start().await;
    let gate = Gate::from_mode(&config_of(&jwks).access).unwrap();
    let now = now();
    let good = service_claims(&jwks, now);
    let team = holding(&signed(&good));
    assert_eq!(
        gate.common_name(&team, now).await.as_deref(),
        Some(CONSUMER)
    );
    jwks.serve(json!({"keys": [jwk(KID, team_pair()), jwk("team-key-2", other_pair())]}));
    let rotated = holding(&sign("team-key-2", other_pair(), &good));
    assert_eq!(gate.common_name(&rotated, now + 1).await, None);
    assert_eq!(jwks.hits(), 1);
    let later = now + 61;
    assert_eq!(
        gate.common_name(&rotated, later).await.as_deref(),
        Some(CONSUMER)
    );
    assert_eq!(jwks.hits(), 2);
}

#[tokio::test]
async fn the_common_name_is_logged_and_the_token_and_the_secret_never_are() {
    let jwks = Jwks::start().await;
    let addr = free_address();
    let mut feed = Service::start(
        BINARY,
        &[
            ("SSP_FEED_BIND", addr.to_string()),
            ("SSP_ACCESS_TEAM_DOMAIN", jwks.team_domain.clone()),
            ("SSP_FEED_ACCESS_AUD", FEED_AUDIENCE.to_string()),
            ("SSP_ARCHIVE_DIR", archive().display().to_string()),
        ],
    );
    feed.wait_for_line("serving the market data API");
    let token = signed(&service_claims(&jwks, now()));
    let sent = token.clone();
    let (status, body) = spawn_blocking(move || {
        let headers = [
            (JWT_HEADER, sent.as_str()),
            ("cf-access-client-secret", SECRET),
        ];
        get_with(addr, DAYS, &headers)
    })
    .await
    .unwrap();
    assert_eq!(status, 200, "{body}");
    let lines = feed
        .wait_for_line(&format!("common_name={CONSUMER}"))
        .join("\n");
    assert!(!lines.contains(&token), "{lines}");
    assert!(!lines.contains(SECRET), "{lines}");
    assert!(feed.terminate().success());
}

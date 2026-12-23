use crate::config::{AccessMode, AccessSettings};
use crate::http::AppState;
use crate::http::error::ApiError;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use ssp_core::access::keys::{KeyCache, KeySet};
use ssp_core::access::token::{AccessError, Expected, key_id, verify};
use std::time::Duration;
use tokio::sync::Mutex;

pub const JWT_HEADER: &str = "cf-access-jwt-assertion";
pub const CERTS_PATH: &str = "/cdn-cgi/access/certs";
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessEmail(pub String);

pub enum AccessGate {
    Jwt(Box<JwtGate>),
    Development(String),
    Closed,
}

pub struct JwtGate {
    expected: Expected,
    certs_url: String,
    client: reqwest::Client,
    cache: Mutex<KeyCache>,
}

impl AccessGate {
    pub fn from_mode(mode: &AccessMode) -> anyhow::Result<Self> {
        Ok(match mode {
            AccessMode::Required(Some(settings)) => Self::Jwt(Box::new(JwtGate::new(settings)?)),
            AccessMode::Development(Some(email)) => Self::Development(email.clone()),
            AccessMode::Required(None) | AccessMode::Development(None) => Self::Closed,
        })
    }

    pub async fn email(&self, headers: &HeaderMap, now_unix_seconds: i64) -> Option<String> {
        match self {
            Self::Closed => None,
            Self::Development(email) => Some(email.clone()),
            Self::Jwt(gate) => {
                let token = headers.get(JWT_HEADER)?.to_str().ok()?;
                gate.email(token, now_unix_seconds).await
            }
        }
    }
}

impl JwtGate {
    pub fn new(settings: &AccessSettings) -> anyhow::Result<Self> {
        Ok(Self {
            expected: Expected {
                audience: settings.audience.clone(),
                issuer: settings.team_domain.clone(),
            },
            certs_url: format!("{}{CERTS_PATH}", settings.team_domain),
            client: reqwest::Client::builder().timeout(FETCH_TIMEOUT).build()?,
            cache: Mutex::new(KeyCache::default()),
        })
    }

    async fn email(&self, token: &str, now: i64) -> Option<String> {
        self.checked(token, now, verify)
            .await
            .map(|identity| identity.email)
    }

    pub async fn checked<T>(
        &self,
        token: &str,
        now: i64,
        verify: impl Fn(&str, &KeySet, &Expected, i64) -> Result<T, AccessError>,
    ) -> Option<T> {
        let kid = key_id(token).ok()?;
        let mut cache = self.cache.lock().await;
        if cache.should_fetch(&kid, now) {
            match self.fetch().await {
                Ok(keys) => cache.store(keys, now),
                Err(error) => {
                    tracing::warn!(
                        "the Access keys could not be read from {}: {error}",
                        self.certs_url
                    );
                    cache.fetch_failed(now);
                }
            }
        }
        match verify(token, cache.keys(), &self.expected, now) {
            Ok(identity) => Some(identity),
            Err(error) => {
                tracing::info!(reason = error.kind(), "an Access JWT was refused");
                None
            }
        }
    }

    async fn fetch(&self) -> anyhow::Result<KeySet> {
        let response = self.client.get(&self.certs_url).send().await?;
        let body = response.error_for_status()?.bytes().await?;
        Ok(KeySet::from_jwks(&body)?)
    }
}

pub async fn require_access(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let now = state.clock.now().unix_timestamp();
    match state.gate.email(request.headers(), now).await {
        Some(email) => {
            request.extensions_mut().insert(AccessEmail(email));
            next.run(request).await
        }
        None => ApiError::access_required().into_response(),
    }
}

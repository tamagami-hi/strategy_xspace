use crate::config::{AccessMode, AccessSettings};
use axum::http::HeaderMap;
use ssp_core::access::keys::{KeyCache, KeySet};
use ssp_core::access::token::{Expected, key_id, verify_service};
use std::time::Duration;
use tokio::sync::Mutex;

pub const JWT_HEADER: &str = "cf-access-jwt-assertion";
pub const CERTS_PATH: &str = "/cdn-cgi/access/certs";
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

pub enum Gate {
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

impl Gate {
    pub fn from_mode(mode: &AccessMode) -> anyhow::Result<Self> {
        Ok(match mode {
            AccessMode::Required(Some(settings)) => Self::Jwt(Box::new(JwtGate::new(settings)?)),
            AccessMode::Development(Some(name)) => Self::Development(name.clone()),
            AccessMode::Required(None) | AccessMode::Development(None) => Self::Closed,
        })
    }

    pub async fn common_name(&self, headers: &HeaderMap, now: i64) -> Option<String> {
        match self {
            Self::Closed => None,
            Self::Development(name) => Some(name.clone()),
            Self::Jwt(gate) => {
                let token = headers.get(JWT_HEADER)?.to_str().ok()?;
                gate.common_name(token, now).await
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

    async fn common_name(&self, token: &str, now: i64) -> Option<String> {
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
        match verify_service(token, cache.keys(), &self.expected, now) {
            Ok(identity) => Some(identity.common_name),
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

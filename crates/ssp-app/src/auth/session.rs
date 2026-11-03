use crate::auth::cookie::{CSRF_HEADER, session_value};
use crate::auth::gate::AccessEmail;
use crate::auth::token::sha256;
use crate::db::sessions::{self, SessionRow};
use crate::db::users::{self, UserRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use aws_lc_rs::constant_time::verify_slices_are_equal;
use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method};
use std::net::{IpAddr, SocketAddr};

const CONNECTING_IP: &str = "cf-connecting-ip";
const USER_AGENT_CHARS: usize = 512;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Client {
    pub address: Option<String>,
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SignedIn {
    pub user: UserRow,
    pub session: SessionRow,
    pub access_email: String,
    pub client: Client,
}

pub struct Changing(pub SignedIn);

pub struct Admin(pub SignedIn);

#[derive(Clone)]
pub(crate) struct Authentication(pub Result<SignedIn, ApiError>);

impl Client {
    pub fn of(parts: &Parts) -> Self {
        let forwarded = header_text(&parts.headers, CONNECTING_IP)
            .and_then(|text| text.trim().parse::<IpAddr>().ok());
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(addr)| addr.ip());
        Self {
            address: forwarded.or(peer).map(|ip| ip.to_string()),
            user_agent: header_text(&parts.headers, "user-agent")
                .map(|agent| agent.chars().take(USER_AGENT_CHARS).collect()),
        }
    }
}

fn header_text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

impl FromRequestParts<AppState> for Client {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, ApiError> {
        Ok(Self::of(parts))
    }
}

impl FromRequestParts<AppState> for AccessEmail {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, ApiError> {
        parts
            .extensions
            .get::<AccessEmail>()
            .cloned()
            .ok_or_else(ApiError::access_required)
    }
}

impl FromRequestParts<AppState> for SignedIn {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        authenticate(parts, state, false).await
    }
}

impl FromRequestParts<AppState> for Changing {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        authenticate(parts, state, true).await.map(Self)
    }
}

impl FromRequestParts<AppState> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let signed = authenticate(parts, state, false).await?;
        if !signed.user.is_admin() {
            return Err(ApiError::forbidden());
        }
        Ok(Self(signed))
    }
}

fn changes_state(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

async fn authenticate(
    parts: &Parts,
    state: &AppState,
    allow_password_change: bool,
) -> Result<SignedIn, ApiError> {
    if let Some(Authentication(result)) = parts.extensions.get::<Authentication>() {
        let signed = result.clone()?;
        if signed.user.must_change_password && !allow_password_change {
            return Err(ApiError::password_change_required());
        }
        return Ok(signed);
    }
    let pool = state.pool()?;
    let AccessEmail(access_email) = parts
        .extensions
        .get::<AccessEmail>()
        .cloned()
        .ok_or_else(ApiError::access_required)?;
    let cookie = session_value(&parts.headers).ok_or_else(ApiError::session_expired)?;
    let id_hash = sha256(&cookie);
    let session = sessions::by_hash(pool, &id_hash)
        .await?
        .ok_or_else(ApiError::session_expired)?;
    let user = users::by_id(pool, session.user_id)
        .await?
        .ok_or_else(ApiError::session_expired)?;
    if !user.active {
        return Err(ApiError::account_disabled());
    }
    let now = state.clock.now();
    if !session.live_at(now) {
        return Err(ApiError::session_expired());
    }
    if user.email != access_email {
        sessions::revoke(pool, &id_hash, now).await?;
        return Err(ApiError::identity_mismatch());
    }
    if changes_state(&parts.method) {
        let sent = header_text(&parts.headers, CSRF_HEADER).unwrap_or_default();
        if verify_slices_are_equal(sent.as_bytes(), session.csrf_token.as_bytes()).is_err() {
            return Err(ApiError::csrf());
        }
    }
    if user.must_change_password && !allow_password_change {
        return Err(ApiError::password_change_required());
    }
    sessions::seen(pool, &id_hash, now).await?;
    Ok(SignedIn {
        user,
        session,
        access_email,
        client: Client::of(parts),
    })
}

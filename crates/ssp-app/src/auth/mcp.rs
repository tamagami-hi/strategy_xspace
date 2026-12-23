use crate::auth::gate::{JWT_HEADER, JwtGate};
use crate::auth::session::{Client, SignedIn};
use crate::auth::token::sha256;
use crate::config::{AccessMode, AccessSettings};
use crate::db::mcp_clients::{self, McpClientRow};
use crate::db::sessions::SessionRow;
use crate::db::{settings, users};
use crate::http::AppState;
use crate::http::error::ApiError;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use ssp_core::access::token::verify_service;

pub const CLIENT_ID_HEADER: &str = "cf-access-client-id";
pub const STRIPPED: [&str; 3] = ["authorization", CLIENT_ID_HEADER, "cf-access-client-secret"];
const SESSION_HOURS: i64 = 1;
const NO_SERVICE_TOKEN: &str = "the request carries no valid service token";

pub enum McpGate {
    Jwt(Box<JwtGate>),
    Development,
    Closed,
}

#[derive(Debug, Clone)]
pub struct McpCaller {
    pub client: McpClientRow,
    pub signed: SignedIn,
}

impl McpGate {
    pub fn from_config(access: &AccessMode, mcp: Option<&AccessSettings>) -> anyhow::Result<Self> {
        Ok(match (access, mcp) {
            (AccessMode::Required(_), Some(settings)) => {
                Self::Jwt(Box::new(JwtGate::new(settings)?))
            }
            (AccessMode::Required(_), None) => Self::Closed,
            (AccessMode::Development(_), _) => Self::Development,
        })
    }

    pub fn configured(&self) -> bool {
        !matches!(self, Self::Closed)
    }

    pub async fn client_id(&self, headers: &HeaderMap, now: i64) -> Option<String> {
        match self {
            Self::Closed => None,
            Self::Development => headers
                .get(CLIENT_ID_HEADER)
                .and_then(|value| value.to_str().ok())
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty()),
            Self::Jwt(gate) => {
                let token = headers.get(JWT_HEADER)?.to_str().ok()?;
                gate.checked(token, now, verify_service)
                    .await
                    .map(|identity| identity.common_name)
            }
        }
    }
}

pub async fn require_mcp_client(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let now = state.clock.now();
    let client_id = state
        .mcp_gate
        .client_id(&parts.headers, now.unix_timestamp())
        .await;
    for name in STRIPPED {
        parts.headers.remove(name);
    }
    let client = Client::of(&parts);
    match admit(&state, client_id, client, now).await {
        Ok(caller) => {
            parts.extensions.insert(caller);
            next.run(Request::from_parts(parts, body)).await
        }
        Err(error) => error.into_response(),
    }
}

async fn admit(
    state: &AppState,
    client_id: Option<String>,
    client: Client,
    now: time::OffsetDateTime,
) -> Result<McpCaller, ApiError> {
    let client_id = client_id.ok_or_else(|| ApiError {
        message: NO_SERVICE_TOKEN.to_string(),
        ..ApiError::access_required()
    })?;
    let pool = state.pool()?;
    if !settings::mcp_enabled(pool).await? {
        return Err(ApiError::mcp_off());
    }
    let row = mcp_clients::live_by_client_id(pool, &client_id)
        .await?
        .ok_or_else(ApiError::mcp_unknown_client)?;
    let mut user = users::by_id(pool, row.user_id)
        .await?
        .ok_or_else(ApiError::mcp_unknown_client)?;
    if !user.active {
        return Err(ApiError::account_disabled());
    }
    if user.must_change_password {
        return Err(ApiError::password_change_required());
    }
    user.role = users::USER.to_string();
    mcp_clients::used(pool, row.id, client.address.as_deref(), now).await?;
    let session = SessionRow {
        id_hash: sha256(&format!("mcp:{}", row.id)),
        user_id: user.id,
        csrf_token: String::new(),
        expires_at: now + time::Duration::hours(SESSION_HOURS),
        revoked_at: None,
    };
    let signed = SignedIn {
        user,
        session,
        access_email: format!("mcp:{}", row.name),
        client,
    };
    Ok(McpCaller {
        client: row,
        signed,
    })
}

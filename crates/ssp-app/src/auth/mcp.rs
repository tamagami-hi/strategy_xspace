use crate::admin::mcp_clients::{MOST_CLIENT_ID, looks_secret};
use crate::auth::gate::{JWT_HEADER, JwtGate};
use crate::auth::session::{Client, SignedIn};
use crate::auth::token::sha256;
use crate::config::{AccessMode, AccessSettings};
use crate::db::mcp_clients::{self, McpClientRow};
use crate::db::sessions::SessionRow;
use crate::db::{settings, users};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::limits::refusals::Caller;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use ssp_core::access::token::verify_service;
use time::OffsetDateTime;

pub const CLIENT_ID_HEADER: &str = "cf-access-client-id";
pub const STRIPPED: [&str; 3] = ["authorization", CLIENT_ID_HEADER, "cf-access-client-secret"];
const SESSION_HOURS: i64 = 1;
const NO_SERVICE_TOKEN: &str = "the request carries no valid service token";
const NOT_CONFIGURED: &str = "mcp_not_configured";
const TOKEN_MISSING: &str = "token_missing";
const REVOKED: &str = "mcp_revoked";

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

    async fn client_id(&self, headers: &HeaderMap, now: i64) -> Result<String, String> {
        let named = |name| headers.get(name).and_then(|value| value.to_str().ok());
        match self {
            Self::Closed => Err(NOT_CONFIGURED.to_string()),
            Self::Development => named(CLIENT_ID_HEADER)
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .ok_or_else(|| TOKEN_MISSING.to_string()),
            Self::Jwt(gate) => {
                let token = named(JWT_HEADER).ok_or(TOKEN_MISSING)?;
                let checked = gate.checked(token, now, verify_service).await;
                checked
                    .map(|identity| identity.common_name)
                    .map_err(|error| format!("token_{}", error.kind()))
            }
        }
    }
}

struct Refused {
    error: Box<ApiError>,
    reason: Option<&'static str>,
}

impl Refused {
    fn because(error: ApiError, reason: &'static str) -> Self {
        Self {
            error: Box::new(error),
            reason: Some(reason),
        }
    }
}

impl From<ApiError> for Refused {
    fn from(error: ApiError) -> Self {
        let reason = error.code;
        Self::because(error, reason)
    }
}

impl From<sqlx::Error> for Refused {
    fn from(error: sqlx::Error) -> Self {
        Self {
            error: Box::new(error.into()),
            reason: None,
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
    match admitted(&state, client_id, client, now).await {
        Ok(caller) => {
            parts.extensions.insert(caller);
            next.run(Request::from_parts(parts, body)).await
        }
        Err(error) => error.into_response(),
    }
}

async fn admitted(
    state: &AppState,
    client_id: Result<String, String>,
    client: Client,
    now: OffsetDateTime,
) -> Result<McpCaller, ApiError> {
    let client_id = match client_id {
        Ok(client_id) => client_id,
        Err(reason) => {
            let caller = Caller::Address(client.address.as_deref());
            record(state, &caller, &reason, &client, now).await;
            return Err(ApiError {
                message: NO_SERVICE_TOKEN.to_string(),
                ..ApiError::access_required()
            });
        }
    };
    let pool = state.pool()?;
    let row = mcp_clients::newest_by_client_id(pool, &client_id).await?;
    let refused = match admit(pool, row.as_ref(), &client, now).await {
        Ok(caller) => return Ok(caller),
        Err(refused) => refused,
    };
    if let Some(reason) = refused.reason {
        let caller = match &row {
            Some(row) => Caller::Connection(row),
            None if may_be_kept(&client_id) => Caller::ClientId(&client_id),
            None => Caller::Address(client.address.as_deref()),
        };
        record(state, &caller, reason, &client, now).await;
    }
    Err(*refused.error)
}

fn may_be_kept(client_id: &str) -> bool {
    client_id.len() <= MOST_CLIENT_ID && !looks_secret(client_id)
}

async fn record(
    state: &AppState,
    caller: &Caller<'_>,
    reason: &str,
    client: &Client,
    now: OffsetDateTime,
) {
    let Some(pool) = &state.db else {
        return;
    };
    let (refusals, address) = (&state.limits.refusals, client.address.as_deref());
    if let Err(error) = refusals.record(pool, caller, reason, address, now).await {
        tracing::error!("a refused MCP connection could not be written to the audit log: {error}");
    }
}

async fn admit(
    pool: &PgPool,
    row: Option<&McpClientRow>,
    client: &Client,
    now: OffsetDateTime,
) -> Result<McpCaller, Refused> {
    if !settings::mcp_enabled(pool).await? {
        return Err(ApiError::mcp_off().into());
    }
    let row = row.ok_or_else(ApiError::mcp_unknown_client)?;
    if row.revoked_at.is_some() {
        return Err(Refused::because(ApiError::mcp_unknown_client(), REVOKED));
    }
    let mut user = users::by_id(pool, row.user_id)
        .await?
        .ok_or_else(ApiError::mcp_unknown_client)?;
    if !user.active {
        return Err(ApiError::account_disabled().into());
    }
    if user.must_change_password {
        return Err(ApiError::password_change_required().into());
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
        client: client.clone(),
    };
    Ok(McpCaller {
        client: row.clone(),
        signed,
    })
}

use crate::db::holdouts::LockedDates;
use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::{Map, Value, json};
use ssp_core::feed::FeedError;
use ssp_core::instrument::KeyError;
use time::Date;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Detail {
    pub path: String,
    pub problem: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    pub details: Vec<Value>,
    pub request_id: Option<String>,
    pub retry_after: Option<u64>,
}

pub(crate) fn of_the_family(name: &str) -> String {
    format!("your strategy \"{name}\", of the same family of copies")
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            details: Vec::new(),
            request_id: None,
            retry_after: None,
        }
    }

    pub fn access_required() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "access_required", "")
    }

    pub fn invalid_credentials() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "the username or the password is wrong",
        )
    }

    pub fn session_expired() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "session_expired",
            "no session is signed in",
        )
    }

    pub fn account_disabled() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "account_disabled",
            "this account is disabled",
        )
    }

    pub fn csrf() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "csrf",
            "the request lacks this session's X-SSP-CSRF header",
        )
    }

    pub fn password_change_required() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "password_change_required",
            "change the password first",
        )
    }

    pub fn mcp_off() -> Self {
        Self::new(StatusCode::FORBIDDEN, "mcp_off", "MCP is switched off")
    }

    pub fn mcp_unknown_client() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "mcp_unknown_client",
            "this connection is not registered, or was revoked",
        )
    }

    pub fn forbidden() -> Self {
        Self::new(StatusCode::FORBIDDEN, "forbidden", "the admin's route")
    }

    pub fn from_feed(error: FeedError) -> Self {
        if matches!(error, FeedError::Internal(_)) {
            return Self::internal(error);
        }
        let status = StatusCode::from_u16(error.status());
        let status = status.unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        Self::new(status, error.code(), error.to_string())
    }

    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", "not found")
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, "conflict", message)
    }

    pub fn what_if_moved(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, "what_if_moved", message)
    }

    pub fn live_has_no_clock() -> Self {
        let message = "the running day follows the market: it has no clock to set and no seed";
        Self::new(StatusCode::CONFLICT, "live_has_no_clock", message)
    }

    pub fn live_not_open(state: &'static str) -> Self {
        let words = format!("the running day is not open: {state}");
        let mut error = Self::new(StatusCode::CONFLICT, "live_not_open", words.clone());
        error.details = vec![json!({ "code": state, "words": words })];
        error
    }

    pub fn limit_reached(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, "limit_reached", message)
    }

    pub fn too_large(message: impl Into<String>) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, "too_large", message)
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "bad_request", message)
    }

    pub fn rate_limited(message: impl Into<String>, retry_after: u64) -> Self {
        let mut error = Self::new(StatusCode::TOO_MANY_REQUESTS, "rate_limited", message);
        error.retry_after = Some(retry_after);
        error
    }

    pub fn validation(message: impl Into<String>, details: Vec<Detail>) -> Self {
        let mut error = Self::new(StatusCode::BAD_REQUEST, "validation_failed", message);
        error.details = details.iter().map(|detail| json!(detail)).collect();
        error
    }

    pub fn invalid(message: impl Into<String>, details: Vec<Value>) -> Self {
        let mut error = Self::new(StatusCode::BAD_REQUEST, "validation_failed", message);
        error.details = details;
        error
    }

    pub fn key_refused(field: &str, text: &str, error: &KeyError) -> Self {
        let message = format!("{field} {text:?} is refused: {error}");
        let mut refused = Self::new(StatusCode::BAD_REQUEST, error.code(), message);
        refused.details = vec![json!({ "path": field })];
        refused
    }

    pub fn unconfigured(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, "unconfigured", message)
    }

    pub fn cannot_run(message: impl Into<String>, details: Vec<Value>) -> Self {
        let mut error = Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
            message,
        );
        error.details = details;
        error
    }

    pub fn not_backtestable(message: impl Into<String>, details: Vec<Value>) -> Self {
        let mut error = Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "not_backtestable",
            message,
        );
        error.details = details;
        error
    }

    pub fn book_refused(code: &'static str, reason: &'static str, words: String) -> Self {
        let mut error = Self::new(StatusCode::UNPROCESSABLE_ENTITY, code, words.clone());
        error.details = vec![json!({ "code": reason, "words": words })];
        error
    }

    pub fn market_open(closes_ts: Option<i64>) -> Self {
        let message = "a strategy is attached once the market has closed";
        let mut error = Self::new(StatusCode::CONFLICT, "market_open", message);
        error.details = vec![json!({ "closes_ts": closes_ts })];
        error
    }

    pub fn scan_unread() -> Self {
        let message = "no source-day is scanned yet: it answers once a market scan has read the \
                       archive";
        Self::new(StatusCode::CONFLICT, "scan_unread", message)
    }

    pub fn awaiting_scan(watched: &str, date: Date) -> Self {
        let message = format!(
            "{watched} on {date} is not scanned yet: it opens once a market scan has read the day"
        );
        Self::new(StatusCode::CONFLICT, "awaiting_scan", message)
    }

    pub fn source_refused(
        watched: &str,
        date: Date,
        state: ssp_core::scan::ScanState,
        reason: Option<String>,
    ) -> Self {
        let state = state.name().replace('_', " ");
        let message = match reason {
            Some(reason) => format!("{watched} on {date} is {state} by the market scan: {reason}"),
            None => format!("{watched} on {date} is {state} by the market scan"),
        };
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, "source_refused", message)
    }

    pub fn holdout_locked(locked: &LockedDates) -> Self {
        let (from_date, to_date) = (locked.from_date, locked.to_date);
        let message = match locked.own {
            true => format!("the strategy's hold-out from {from_date} to {to_date} is locked"),
            false => format!(
                "the hold-out from {from_date} to {to_date} of {}, is locked",
                of_the_family(&locked.strategy_name)
            ),
        };
        let mut error = Self::new(StatusCode::CONFLICT, "holdout_locked", message);
        error.details = vec![json!({
            "from_date": from_date.to_string(),
            "to_date": to_date.to_string(),
        })];
        error
    }

    pub fn holdout_spent(message: impl Into<String>, details: Vec<Value>) -> Self {
        Self {
            details,
            ..Self::new(StatusCode::CONFLICT, "holdout_spent", message)
        }
    }

    pub fn internal(error: impl std::fmt::Display) -> Self {
        let request_id = uuid::Uuid::now_v7().to_string();
        tracing::error!(request_id = %request_id, "internal error: {error}");
        let mut internal = Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "internal error",
        );
        internal.request_id = Some(request_id);
        internal
    }

    pub fn body(&self) -> Value {
        let mut error = Map::new();
        error.insert("code".into(), json!(self.code));
        error.insert("message".into(), json!(self.message));
        if !self.details.is_empty() {
            error.insert("details".into(), Value::Array(self.details.clone()));
        }
        if let Some(request_id) = &self.request_id {
            error.insert("request_id".into(), json!(request_id));
        }
        json!({ "error": error })
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let response = (self.status, Json(self.body())).into_response();
        match self.retry_after {
            Some(seconds) => (
                [(axum::http::header::RETRY_AFTER, seconds.to_string())],
                response,
            )
                .into_response(),
            None => response,
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::internal(error)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/error.rs"]
mod tests;

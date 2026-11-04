use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::json;
use ssp_core::feed::FeedError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Meta {
    pub source: &'static str,
    pub origin: Option<String>,
    pub axis_untrusted: bool,
    pub as_of_ts: Option<u64>,
    pub truncated_at: Option<&'static str>,
    pub next_cursor: Option<String>,
    pub request_id: String,
}

impl Meta {
    pub fn new(source: &'static str, request_id: &RequestId) -> Self {
        Self {
            source,
            origin: None,
            axis_untrusted: false,
            as_of_ts: None,
            truncated_at: None,
            next_cursor: None,
            request_id: request_id.0.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestId(pub String);

impl RequestId {
    pub fn fresh() -> Self {
        Self(uuid::Uuid::now_v7().to_string())
    }
}

#[derive(Serialize)]
struct Answer<'a, T> {
    data: T,
    meta: &'a Meta,
}

pub fn answer<T: Serialize>(data: T, meta: &Meta) -> Response {
    Json(Answer { data, meta }).into_response()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    pub request_id: String,
    pub retry_after: Option<u64>,
}

impl Failure {
    pub fn of(error: &FeedError, request_id: &RequestId) -> Self {
        Self {
            status: StatusCode::from_u16(error.status())
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            code: error.code(),
            message: error.to_string(),
            request_id: request_id.0.clone(),
            retry_after: None,
        }
    }

    pub fn access_required(request_id: &RequestId) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            code: "access_required",
            message: "a valid Access service token is required".to_string(),
            request_id: request_id.0.clone(),
            retry_after: None,
        }
    }

    pub fn rate_limited(request_id: &RequestId) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: "rate_limited",
            message: "too many requests".to_string(),
            request_id: request_id.0.clone(),
            retry_after: Some(1),
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let body = json!({ "error": {
            "code": self.code,
            "message": self.message,
            "request_id": self.request_id,
        }});
        let mut response = (self.status, Json(body)).into_response();
        if let Some(seconds) = self.retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
    }
}

use axum::Json;
use axum::extract::{FromRequestParts, Query};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused_frames: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day_files: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread_days: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<Vec<String>>,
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
            refused_frames: None,
            day_files: None,
            unread_days: None,
            unreadable: None,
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

fn refused(parts: &Parts, text: String) -> Failure {
    let id = parts.extensions.get::<RequestId>().cloned();
    Failure::of(
        &FeedError::BadRequest(text),
        &id.unwrap_or_else(RequestId::fresh),
    )
}

pub struct Params<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequestParts<S> for Params<T> {
    type Rejection = Failure;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Failure> {
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(params)) => Ok(Self(params)),
            Err(rejection) => Err(refused(parts, rejection.body_text())),
        }
    }
}

const KEY: &str = "key";
const RETIRED: &str = "security_id";

pub type Pairs = Vec<(String, String)>;

pub fn keys_of(pairs: &[(String, String)]) -> Result<Vec<String>, FeedError> {
    if pairs.iter().any(|(name, _)| name == RETIRED) {
        return Err(FeedError::BadRequest(
            "security_id is retired: address instruments with key=…".to_string(),
        ));
    }
    let named = pairs.iter().filter(|(name, _)| name == KEY);
    Ok(named.map(|(_, value)| value.clone()).collect())
}

pub struct Keys(pub Vec<String>);

impl<S: Send + Sync> FromRequestParts<S> for Keys {
    type Rejection = Failure;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Failure> {
        let pairs = match Query::<Pairs>::from_request_parts(parts, state).await {
            Ok(Query(pairs)) => pairs,
            Err(rejection) => return Err(refused(parts, rejection.body_text())),
        };
        keys_of(&pairs).map(Self).map_err(|error| {
            let id = parts.extensions.get::<RequestId>().cloned();
            Failure::of(&error, &id.unwrap_or_else(RequestId::fresh))
        })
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

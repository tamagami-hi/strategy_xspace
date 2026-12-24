use crate::auth::mcp::McpCaller;
use crate::auth::session::Authentication;
use crate::db::audit::{self, AuditEvent};
use crate::http::{AppState, routes};
use crate::mcp::tools::{Answer, Ask, Tool, ToolError};
use crate::mcp::turns::Turns;
use axum::body::{Body, Bytes, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tower::ServiceExt;

pub const BUSY: &str = "busy";
pub const MOST_BYTES: usize = 49_152;
pub const CALL_TIME: Duration = Duration::from_secs(50);
const LOGGED_BYTES: usize = 2048;
const ROUTE_BYTES: usize = 8 * 1024 * 1024;
const DOCUMENT_KEYS: [&str; 1] = ["spec"];
const LONGEST_NAME: usize = 128;

#[derive(Debug, Clone, PartialEq)]
pub enum CallError {
    Tool(ToolError),
    Busy(u64),
    TooLarge { bytes: usize, less: &'static str },
    RouteTooLarge { less: &'static str },
    TimedOut,
    Internal(Option<String>),
}

impl From<ToolError> for CallError {
    fn from(error: ToolError) -> Self {
        Self::Tool(error)
    }
}

impl CallError {
    pub fn code(&self) -> String {
        match self {
            Self::Tool(error) => error.code(),
            Self::Busy(_) => BUSY.to_string(),
            Self::TooLarge { .. } | Self::RouteTooLarge { .. } => "too_large".to_string(),
            Self::TimedOut => "timed_out".to_string(),
            Self::Internal(_) => "internal".to_string(),
        }
    }

    pub fn body(&self) -> Value {
        match self {
            Self::Tool(error) => error.body(),
            Self::Busy(seconds) => json!({"error": {
                "code": BUSY,
                "message": format!("too many calls at once: try again in {seconds} seconds"),
            }}),
            Self::TooLarge { bytes, less } => json!({"error": {
                "code": "too_large",
                "message": format!("the answer is {bytes} bytes and the most is {MOST_BYTES}: {less}"),
            }}),
            Self::RouteTooLarge { less } => json!({"error": {
                "code": "too_large",
                "message": format!(
                    "the answer is over {ROUTE_BYTES} bytes before it is cut, the most a tool reads: {less}"
                ),
            }}),
            Self::TimedOut => json!({"error": {
                "code": "timed_out",
                "message": format!("the call took over {} seconds", CALL_TIME.as_secs()),
            }}),
            Self::Internal(request_id) => {
                json!({"error": {"code": "internal", "request_id": request_id}})
            }
        }
    }
}

pub async fn call(
    state: &AppState,
    turns: &Turns,
    caller: &McpCaller,
    tool: &Tool,
    arguments: Value,
) -> Result<String, CallError> {
    if let Err(error) = state.limits.request(&caller.signed, state.clock.now()) {
        return Err(CallError::Busy(error.retry_after.unwrap_or(1)));
    }
    let answered = tokio::time::timeout(CALL_TIME, async {
        let _turn = turns
            .take(caller.client.id)
            .await
            .ok_or(CallError::Busy(turns.wait_seconds()))?;
        answer(state, caller, tool, arguments).await
    })
    .await;
    answered.unwrap_or(Err(CallError::TimedOut))
}

async fn read_whole(body: Body, tool: &Tool) -> Result<Bytes, CallError> {
    to_bytes(body, ROUTE_BYTES)
        .await
        .map_err(|_| CallError::RouteTooLarge { less: tool.less })
}

async fn answer(
    state: &AppState,
    caller: &McpCaller,
    tool: &Tool,
    arguments: Value,
) -> Result<String, CallError> {
    let (method, path, query, body) = match (tool.ask)(arguments.clone())? {
        Ask::Text(text) => return sized(text, tool),
        Ask::Route {
            method,
            path,
            query,
            body,
        } => (method, path, query, body),
    };
    let mut uri = path;
    if !query.is_empty() {
        let mut encoded = form_urlencoded::Serializer::new(String::new());
        for (name, value) in &query {
            encoded.append_pair(name, value);
        }
        uri = format!("{uri}?{}", encoded.finish());
    }
    let mut request = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(body) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(body.to_string())
        }
        None => Body::empty(),
    };
    let mut request = request
        .body(body)
        .map_err(|error| CallError::Tool(ToolError::BadArguments(error.to_string())))?;
    request
        .extensions_mut()
        .insert(Authentication(Ok(caller.signed.clone())));
    let response = routes()
        .with_state(state.clone())
        .oneshot(request)
        .await
        .map_err(|_| CallError::Internal(None))?;
    let status = response.status();
    let retry_after = response
        .headers()
        .get(header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.parse().ok());
    let bytes = read_whole(response.into_body(), tool).await?;
    let body: Value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).map_err(|_| CallError::Internal(None))?
    };
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(CallError::Busy(retry_after.unwrap_or(1)));
    }
    if status.is_server_error() {
        let request_id = body["error"]["request_id"].as_str().map(str::to_string);
        return Err(CallError::Internal(request_id));
    }
    let cut = (tool.cut)(Answer { status, body }, &arguments)?;
    sized(cut.to_string(), tool)
}

fn sized(text: String, tool: &Tool) -> Result<String, CallError> {
    if text.len() > MOST_BYTES {
        return Err(CallError::TooLarge {
            bytes: text.len(),
            less: tool.less,
        });
    }
    Ok(text)
}

pub fn logged_arguments(arguments: &Value) -> Value {
    let size = arguments.to_string().len();
    if size > LOGGED_BYTES {
        return json!({"bytes": size});
    }
    match arguments {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, value)| {
                    if DOCUMENT_KEYS.contains(&key.as_str()) {
                        (key.clone(), json!({"bytes": value.to_string().len()}))
                    } else {
                        (key.clone(), value.clone())
                    }
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

pub fn logged_name(name: &str) -> String {
    if name.len() > LONGEST_NAME {
        return format!("a name of {} bytes", name.len());
    }
    name.to_string()
}

pub struct Logged<'a> {
    pub tool: &'a str,
    pub arguments: &'a Value,
    pub code: Option<String>,
    pub bytes: usize,
    pub started: Instant,
}

pub async fn log(state: &AppState, caller: &McpCaller, logged: Logged<'_>) -> sqlx::Result<()> {
    let pool = state.db.as_ref().ok_or(sqlx::Error::PoolClosed)?;
    let signed = &caller.signed;
    let detail = json!({
        "tool": logged.tool,
        "arguments": logged_arguments(logged.arguments),
        "outcome": if logged.code.is_none() { "ok" } else { "error" },
        "code": logged.code,
        "ms": logged.started.elapsed().as_millis() as u64,
        "bytes": logged.bytes,
    });
    let event = AuditEvent {
        actor_id: Some(signed.user.id),
        actor_username: Some(&signed.user.username),
        action: "mcp_called",
        target_kind: Some("mcp_client"),
        target_id: Some(caller.client.id.to_string()),
        access_email: Some(&signed.access_email),
        address: signed.client.address.as_deref(),
        detail: Some(detail),
    };
    let mut connection = pool.acquire().await?;
    audit::record(&mut connection, &event, state.clock.now()).await
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/call.rs"]
mod tests;

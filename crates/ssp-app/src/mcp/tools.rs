use axum::http::{Method, StatusCode};
use schemars::{JsonSchema, Schema, schema_for};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub less: &'static str,
    pub route: Option<(&'static str, &'static str)>,
    pub example: &'static str,
    pub input: fn() -> Schema,
    pub ask: fn(Value) -> Result<Ask, ToolError>,
    pub cut: fn(Answer, &Value) -> Result<Value, ToolError>,
}

pub struct Answer {
    pub status: StatusCode,
    pub body: Value,
}

pub enum Ask {
    Route {
        method: Method,
        path: String,
        query: Vec<(&'static str, String)>,
        body: Option<Value>,
    },
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolError {
    BadArguments(String),
    Route { status: StatusCode, body: Value },
}

impl ToolError {
    pub fn code(&self) -> String {
        match self {
            Self::BadArguments(_) => "bad_arguments".to_string(),
            Self::Route { body, .. } => body["error"]["code"]
                .as_str()
                .unwrap_or("refused")
                .to_string(),
        }
    }

    pub fn body(&self) -> Value {
        match self {
            Self::BadArguments(message) => {
                json!({"error": {"code": "bad_arguments", "message": message}})
            }
            Self::Route { body, .. } => body.clone(),
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArguments {}

pub fn arguments<T: DeserializeOwned>(value: Value) -> Result<T, ToolError> {
    let value = if value.is_null() { json!({}) } else { value };
    serde_json::from_value(value).map_err(|error| ToolError::BadArguments(error.to_string()))
}

pub fn schema<T: JsonSchema>() -> Schema {
    schema_for!(T)
}

pub fn get(path: impl Into<String>) -> Ask {
    Ask::Route {
        method: Method::GET,
        path: path.into(),
        query: Vec::new(),
        body: None,
    }
}

pub fn plain(answer: Answer, _: &Value) -> Result<Value, ToolError> {
    if answer.status.is_success() {
        return Ok(answer.body);
    }
    Err(ToolError::Route {
        status: answer.status,
        body: answer.body,
    })
}

fn market_status(value: Value) -> Result<Ask, ToolError> {
    arguments::<NoArguments>(value)?;
    Ok(get("/api/v1/market/status"))
}

pub const MARKET_STATUS: Tool = Tool {
    name: "market_status",
    title: "Market status",
    description: "Whether NSE and BSE are open now, the next session, and whether the \
                  market-hours hold is holding backtests. Times are IST.",
    less: "this tool takes no arguments",
    route: Some(("GET", "/api/v1/market/status")),
    example: "{}",
    input: schema::<NoArguments>,
    ask: market_status,
    cut: plain,
};

pub fn all() -> Vec<&'static Tool> {
    vec![&MARKET_STATUS]
}

pub fn find(name: &str) -> Option<&'static Tool> {
    all().into_iter().find(|tool| tool.name == name)
}

pub fn listed(tool: &Tool) -> rmcp::model::Tool {
    let schema = serde_json::to_value((tool.input)()).unwrap_or_else(|_| json!({}));
    let object = match schema {
        Value::Object(object) => object,
        _ => serde_json::Map::new(),
    };
    rmcp::model::Tool::new(tool.name, tool.description, object)
        .with_title(tool.title)
        .with_annotations(
            rmcp::model::ToolAnnotations::with_title(tool.title)
                .read_only(true)
                .open_world(false),
        )
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/tools.rs"]
mod tests;

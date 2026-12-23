use crate::mcp::cut::{columns, list};
use crate::mcp::{manuals, market, research, results, runs, strategies, sweeps, underlyings};
use axum::http::{Method, StatusCode};
use schemars::{JsonSchema, Schema, schema_for};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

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

#[derive(Debug)]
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
    Refused { code: &'static str, message: String },
    Route { status: StatusCode, body: Value },
}

impl ToolError {
    pub fn code(&self) -> String {
        match self {
            Self::BadArguments(_) => "bad_arguments".to_string(),
            Self::Refused { code, .. } => code.to_string(),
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
            Self::Refused { code, message } => {
                json!({"error": {"code": code, "message": message}})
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

pub const DEFAULT_LIMIT: u32 = 20;
const NULL_TYPE: &str = "null";
const UNSAID: [&str; 2] = ["$schema", "title"];

pub fn limited(limit: Option<u32>, most: u32) -> Result<u32, ToolError> {
    limited_or(limit, DEFAULT_LIMIT.min(most), most)
}

pub fn limited_or(limit: Option<u32>, absent: u32, most: u32) -> Result<u32, ToolError> {
    let limit = limit.unwrap_or(absent);
    if !(1..=most).contains(&limit) {
        return Err(ToolError::BadArguments(format!(
            "limit is from 1 to {most}"
        )));
    }
    Ok(limit)
}

pub fn checked_date(name: &str, text: &str) -> Result<time::Date, ToolError> {
    time::Date::parse(
        text,
        time::macros::format_description!("[year]-[month]-[day]"),
    )
    .map_err(|_| ToolError::BadArguments(format!("{name} is a date, YYYY-MM-DD, IST")))
}

pub fn checked_range(from: &str, to: &str, most_days: i64) -> Result<(), ToolError> {
    let (first, last) = (checked_date("from", from)?, checked_date("to", to)?);
    if last < first {
        return Err(ToolError::BadArguments("to is before from".to_string()));
    }
    if (last - first).whole_days() + 1 > most_days {
        return Err(ToolError::BadArguments(format!(
            "from and to span at most {most_days} days"
        )));
    }
    Ok(())
}

pub fn uuid_text(name: &str, text: &str) -> Result<String, ToolError> {
    text.parse::<uuid::Uuid>()
        .map(|id| id.to_string())
        .map_err(|_| ToolError::BadArguments(format!("{name} is an id, a UUID")))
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

pub type Query = Vec<(&'static str, String)>;

pub fn newest_first() -> Query {
    vec![("order", "newest".to_string())]
}

pub fn put(query: &mut Query, name: &'static str, value: Option<String>) {
    if let Some(value) = value {
        query.push((name, value));
    }
}

pub fn paged(
    query: &mut Query,
    limit: Option<u32>,
    most: u32,
    cursor: Option<String>,
) -> Result<(), ToolError> {
    query.push(("limit", limited(limit, most)?.to_string()));
    put(query, "cursor", cursor);
    Ok(())
}

pub fn asked(path: String, query: Query) -> Ask {
    Ask::Route {
        method: Method::GET,
        path,
        query,
        body: None,
    }
}

pub fn listed_by_columns(answer: Answer, field: &str) -> Result<Value, ToolError> {
    let mut body = plain(answer, &Value::Null)?;
    let table = columns(list(&body, field));
    body[field] = table;
    Ok(body)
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
    less: "this tool reads the market's status and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/market/status")),
    example: "{}",
    input: schema::<NoArguments>,
    ask: market_status,
    cut: plain,
};

pub fn all() -> Vec<&'static Tool> {
    vec![
        &MARKET_STATUS,
        &underlyings::LIST_UNDERLYINGS,
        &market::LIST_MARKET_DAYS,
        &market::LIST_CANDLE_DAYS,
        &market::FIND_INSTRUMENTS,
        &market::GET_CHAIN,
        &market::GET_BARS,
        &strategies::LIST_STRATEGIES,
        &strategies::GET_STRATEGY,
        &strategies::GET_STRATEGY_VERSION,
        &strategies::VALIDATE_STRATEGY,
        &strategies::GET_HOLDOUT,
        &runs::LIST_RUNS,
        &runs::LIST_SHARED_RUNS,
        &runs::GET_RUN,
        &results::GET_RUN_METRICS,
        &results::GET_RUN_DAILY,
        &results::GET_RUN_TRADES,
        &results::GET_RUN_BREAKDOWN,
        &results::GET_RUN_SLIPPAGE,
        &runs::LIST_RUN_ADJUSTMENTS,
        &runs::COMPARE_RUNS,
        &sweeps::LIST_SWEEPS,
        &sweeps::GET_SWEEP,
        &sweeps::GET_SWEEP_TRIALS,
        &sweeps::GET_SWEEP_SURFACE,
        &research::LIST_ANALYSES,
        &research::GET_ANALYSIS,
        &research::GET_ANALYSIS_REPORT,
        &research::GET_ANALYSIS_TABLE,
        &research::LIST_JOBS,
        &manuals::READ_MANUAL,
        &strategies::GET_STRATEGY_SCHEMA,
    ]
}

pub fn find(name: &str) -> Option<&'static Tool> {
    all().into_iter().find(|tool| tool.name == name)
}

fn shown_type(kinds: &Value) -> Value {
    let kept: Vec<&Value> = list_of(kinds).filter(|kind| *kind != NULL_TYPE).collect();
    match kept.as_slice() {
        [one] => (*one).clone(),
        _ => json!(kept),
    }
}

fn list_of(kinds: &Value) -> impl Iterator<Item = &Value> {
    kinds
        .as_array()
        .map_or(std::slice::from_ref(kinds), Vec::as_slice)
        .iter()
}

fn shown_property(property: &Value) -> Value {
    let Value::Object(property) = property else {
        return property.clone();
    };
    let kept = property.iter().filter(|(name, _)| *name != "format");
    let shown = kept.map(|(name, value)| match name.as_str() {
        "type" => (name.clone(), shown_type(value)),
        _ => (name.clone(), value.clone()),
    });
    Value::Object(shown.collect())
}

fn shown_schema(schema: &Value) -> Map<String, Value> {
    let Value::Object(schema) = schema else {
        return Map::new();
    };
    let kept = schema
        .iter()
        .filter(|(name, _)| !UNSAID.contains(&name.as_str()));
    let shown = kept.map(|(name, value)| match (name.as_str(), value) {
        ("properties", Value::Object(properties)) => {
            let shown = properties
                .iter()
                .map(|(name, property)| (name.clone(), shown_property(property)));
            (name.clone(), Value::Object(shown.collect()))
        }
        _ => (name.clone(), value.clone()),
    });
    shown.collect()
}

pub fn listed(tool: &Tool) -> rmcp::model::Tool {
    let schema = serde_json::to_value((tool.input)()).unwrap_or_else(|_| json!({}));
    rmcp::model::Tool::new(tool.name, tool.description, shown_schema(&schema))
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

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/arguments.rs"]
mod argument_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/sizes.rs"]
mod size_tests;

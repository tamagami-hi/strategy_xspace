use crate::mcp::tools::{
    Answer, Ask, NoArguments, Tool, ToolError, arguments, asked, get, newest_first, paged, plain,
    put, schema, uuid_text,
};
use crate::mcp::words::{CURSOR, NAME_PART, STRATEGY_ID};
use axum::http::{Method, StatusCode};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

const MOST_STRATEGIES: u32 = 100;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListArguments {
    #[schemars(description = "true to list the archived ones too; false when left out.")]
    pub archived: Option<bool>,
    #[schemars(description = NAME_PART)]
    pub q: Option<String>,
    #[schemars(
        range(min = 1, max = MOST_STRATEGIES),
        description = "Strategies in the page, 1 to 100; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
    pub cursor: Option<String>,
}

fn list_ask(value: Value) -> Result<Ask, ToolError> {
    let given: ListArguments = arguments(value)?;
    let mut query = newest_first();
    let archived = given.archived.map(|archived| archived.to_string());
    put(&mut query, "archived", archived);
    put(&mut query, "q", given.q);
    paged(&mut query, given.limit, MOST_STRATEGIES, given.cursor)?;
    Ok(asked("/api/v1/strategies".to_string(), query))
}

pub const LIST_STRATEGIES: Tool = Tool {
    name: "list_strategies",
    title: "Your strategies",
    description: "The caller's strategies, newest first by when each was made, a page at a time \
                  or by name; archived ones too when archived is true. Names are what a user \
                  typed.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/strategies")),
    example: r#"{"limit":10}"#,
    input: schema::<ListArguments>,
    ask: list_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrategyArguments {
    #[schemars(description = STRATEGY_ID)]
    pub strategy_id: String,
}

fn strategy_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: StrategyArguments = arguments(value)?;
    let id = uuid_text("strategy_id", &asked.strategy_id)?;
    Ok(get(format!("/api/v1/strategies/{id}")))
}

pub const GET_STRATEGY: Tool = Tool {
    name: "get_strategy",
    title: "A strategy",
    description: "One of the caller's strategies: its name, description, times and versions, \
                  each with its underlying, without their documents. get_strategy_version reads \
                  a version's document; latest_version is the newest. locked_holdouts are the \
                  dates no run of it may touch, its own or of another strategy of its copies.",
    less: "read one version with get_strategy_version",
    route: Some(("GET", "/api/v1/strategies/{id}")),
    example: r#"{"strategy_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<StrategyArguments>,
    ask: strategy_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VersionArguments {
    #[schemars(description = STRATEGY_ID)]
    pub strategy_id: String,
    #[schemars(
        range(min = 1),
        description = "The version's number, from 1 to the strategy's latest_version."
    )]
    pub version: i32,
}

fn version_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: VersionArguments = arguments(value)?;
    let id = uuid_text("strategy_id", &asked.strategy_id)?;
    Ok(get(format!(
        "/api/v1/strategies/{id}/versions/{}",
        asked.version
    )))
}

pub const GET_STRATEGY_VERSION: Tool = Tool {
    name: "get_strategy_version",
    title: "A strategy's version",
    description: "One saved version of one of the caller's strategies, its document whole.",
    less: "this tool reads one version and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/strategies/{id}/versions/{version}")),
    example: r#"{"strategy_id":"0190a0a0-0000-7000-8000-000000000001","version":1}"#,
    input: schema::<VersionArguments>,
    ask: version_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ValidateArguments {
    #[schemars(description = "The strategy document, an object as get_strategy_schema says.")]
    pub spec: serde_json::Map<String, Value>,
}

fn validate_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: ValidateArguments = arguments(value)?;
    Ok(Ask::Route {
        method: Method::POST,
        path: "/api/v1/strategies/validate".to_string(),
        query: Vec::new(),
        body: Some(json!({"spec": Value::Object(asked.spec)})),
    })
}

fn validate_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let refused = answer.status == StatusCode::BAD_REQUEST
        && answer.body["error"]["code"] == "validation_failed";
    if refused {
        let issues = answer.body["error"]["details"].clone();
        return Ok(json!({"valid": false, "issues": issues}));
    }
    plain(answer, asked)
}

pub const VALIDATE_STRATEGY: Tool = Tool {
    name: "validate_strategy",
    title: "Check a strategy document",
    description: "Checks a strategy document against the builder's rules and the catalogue, \
                  and saves nothing. A wrong document answers valid false with each issue's \
                  path, problem and message; some show only once others are put right, so check again \
                  after each correction. Read the strategies manual with read_manual first.",
    less: "this tool answers a check and takes nothing to shorten it",
    route: Some(("POST", "/api/v1/strategies/validate")),
    example: r#"{"spec":{"name":"example"}}"#,
    input: schema::<ValidateArguments>,
    ask: validate_ask,
    cut: validate_cut,
};

fn holdout_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: StrategyArguments = arguments(value)?;
    let id = uuid_text("strategy_id", &asked.strategy_id)?;
    Ok(get(format!("/api/v1/strategies/{id}/holdout")))
}

fn holdout_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    if answer.status == StatusCode::NOT_FOUND {
        return Ok(json!({
            "holdout": null,
            "note": "this strategy has no hold-out, or there is no such strategy of yours",
        }));
    }
    plain(answer, asked)
}

pub const GET_HOLDOUT: Tool = Tool {
    name: "get_holdout",
    title: "A strategy's hold-out",
    description: "The dates a strategy's hold-out keeps back, which no reasoning about the \
                  strategy should rest on until it is spent. No tool locks or spends one.",
    less: "this tool reads one hold-out and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/strategies/{id}/holdout")),
    example: r#"{"strategy_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<StrategyArguments>,
    ask: holdout_ask,
    cut: holdout_cut,
};

fn schema_ask(value: Value) -> Result<Ask, ToolError> {
    arguments::<NoArguments>(value)?;
    Ok(get("/api/v1/strategies/schema"))
}

pub const GET_STRATEGY_SCHEMA: Tool = Tool {
    name: "get_strategy_schema",
    title: "The strategy document's schema",
    description: "The JSON Schema every strategy document follows, whole: its fields, their \
                  types and the definitions they refer to. The strategies manual explains it.",
    less: "this tool reads the whole schema and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/strategies/schema")),
    example: "{}",
    input: schema::<NoArguments>,
    ask: schema_ask,
    cut: plain,
};

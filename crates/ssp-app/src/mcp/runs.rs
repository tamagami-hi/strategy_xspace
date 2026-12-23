use crate::mcp::cut::counted;
use crate::mcp::tools::{
    Answer, Ask, Query, Tool, ToolError, arguments, asked, checked_date, listed_by_columns, paged,
    plain, put, schema, uuid_text,
};
use axum::http::Method;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MOST_RUNS: u32 = 25;
const MOST_TRADES: u32 = 100;
const MOST_COMPARED: usize = 6;
const PROGRESS_ROWS: [&str; 4] = [
    "charge_rows",
    "brokerage_rows",
    "lot_size_rows",
    "freeze_rows",
];

fn run_path(run_id: &str, tail: &str) -> Result<String, ToolError> {
    let id = uuid_text("run_id", run_id)?;
    Ok(format!("/api/v1/runs/{id}{tail}"))
}

fn view_query(view: Option<String>) -> Query {
    let mut query = Vec::new();
    put(&mut query, "adjustment", view);
    query
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListArguments {
    pub strategy_id: Option<String>,
    pub status: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

fn list_ask(value: Value) -> Result<Ask, ToolError> {
    let given: ListArguments = arguments(value)?;
    let mut query = Vec::new();
    if let Some(id) = given.strategy_id {
        query.push(("strategy_id", uuid_text("strategy_id", &id)?));
    }
    put(&mut query, "status", given.status);
    paged(&mut query, given.limit, MOST_RUNS, given.cursor)?;
    Ok(asked("/api/v1/runs".to_string(), query))
}

pub const LIST_RUNS: Tool = Tool {
    name: "list_runs",
    title: "Your runs",
    description: "The caller's backtest runs, newest first, a page at a time, optionally of one \
                  strategy or in one status. Runs shared with the caller are in list_shared_runs.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/runs")),
    example: r#"{"limit":10}"#,
    input: schema::<ListArguments>,
    ask: list_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageArguments {
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

fn shared_ask(value: Value) -> Result<Ask, ToolError> {
    let given: PageArguments = arguments(value)?;
    let mut query = Vec::new();
    paged(&mut query, given.limit, MOST_RUNS, given.cursor)?;
    Ok(asked("/api/v1/shared".to_string(), query))
}

pub const LIST_SHARED_RUNS: Tool = Tool {
    name: "list_shared_runs",
    title: "Runs shared with you",
    description: "Runs other users have shared with the caller, with their owner and metrics. \
                  The run tools read each of them by its run_id.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/shared")),
    example: r#"{"limit":10}"#,
    input: schema::<PageArguments>,
    ask: shared_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunArguments {
    pub run_id: String,
}

fn run_ask(value: Value) -> Result<Ask, ToolError> {
    let given: RunArguments = arguments(value)?;
    Ok(asked(run_path(&given.run_id, "")?, Vec::new()))
}

fn run_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    if let Some(progress) = body
        .get_mut("job")
        .and_then(|job| job.get_mut("progress"))
        .and_then(Value::as_object_mut)
    {
        for name in PROGRESS_ROWS {
            if let Some(rows) = progress.get_mut(name) {
                *rows = counted(rows);
            }
        }
    }
    Ok(body)
}

pub const GET_RUN: Tool = Tool {
    name: "get_run",
    title: "A run",
    description: "One run the caller owns or was shared: its strategy, dates, settings, status, \
                  job and analyses. The rows the job read are counted, not listed.",
    less: "this tool reads one run and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/runs/{id}")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<RunArguments>,
    ask: run_ask,
    cut: run_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewArguments {
    pub run_id: String,
    pub view: Option<String>,
}

fn metrics_ask(value: Value) -> Result<Ask, ToolError> {
    let given: ViewArguments = arguments(value)?;
    Ok(asked(
        run_path(&given.run_id, "/metrics")?,
        view_query(given.view),
    ))
}

pub const GET_RUN_METRICS: Tool = Tool {
    name: "get_run_metrics",
    title: "A run's metrics",
    description: "A done run's metrics for one view: base, an adjustment's id, or the current \
                  view when absent. Money is in paise; null is unknown, never zero.",
    less: "this tool reads one view's metrics and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/runs/{id}/metrics")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001","view":"base"}"#,
    input: schema::<ViewArguments>,
    ask: metrics_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DailyArguments {
    pub run_id: String,
    pub view: Option<String>,
    pub date_from: String,
    pub date_to: String,
    pub dte: Option<String>,
    pub weekday: Option<String>,
}

fn daily_ask(value: Value) -> Result<Ask, ToolError> {
    let given: DailyArguments = arguments(value)?;
    checked_date("date_from", &given.date_from)?;
    checked_date("date_to", &given.date_to)?;
    let mut query = view_query(given.view);
    query.push(("date_from", given.date_from));
    query.push(("date_to", given.date_to));
    put(&mut query, "dte", given.dte);
    put(&mut query, "weekday", given.weekday);
    Ok(asked(run_path(&given.run_id, "/daily")?, query))
}

pub const GET_RUN_DAILY: Tool = Tool {
    name: "get_run_daily",
    title: "A run's days",
    description: "A done run's result for each day from date_from to date_to, as columns and \
                  rows, optionally only some days to expiry or weekdays. Money is in paise.",
    less: "ask for a shorter range between date_from and date_to",
    route: Some(("GET", "/api/v1/runs/{id}/daily")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001","date_from":"2026-09-01","date_to":"2026-09-30"}"#,
    input: schema::<DailyArguments>,
    ask: daily_ask,
    cut: |answer, _| listed_by_columns(answer, "days"),
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TradesArguments {
    pub run_id: String,
    pub view: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub dte: Option<String>,
    pub weekday: Option<String>,
    pub month: Option<String>,
    pub side: Option<String>,
    pub leg: Option<String>,
    pub exit_reason: Option<String>,
    pub result: Option<String>,
    pub sort: Option<String>,
    pub order: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

fn trades_ask(value: Value) -> Result<Ask, ToolError> {
    let given: TradesArguments = arguments(value)?;
    let mut query = view_query(given.view);
    for (name, value) in [
        ("date_from", given.date_from),
        ("date_to", given.date_to),
        ("dte", given.dte),
        ("weekday", given.weekday),
        ("month", given.month),
        ("side", given.side),
        ("leg", given.leg),
        ("exit_reason", given.exit_reason),
        ("result", given.result),
        ("sort", given.sort),
        ("order", given.order),
    ] {
        put(&mut query, name, value);
    }
    paged(&mut query, given.limit, MOST_TRADES, given.cursor)?;
    Ok(asked(run_path(&given.run_id, "/trades")?, query))
}

pub const GET_RUN_TRADES: Tool = Tool {
    name: "get_run_trades",
    title: "A run's trades",
    description: "A done run's trades as columns and rows, filtered by date, days to expiry, \
                  weekday, month, side, leg, exit reason or result, a page at a time. Money is in \
                  paise.",
    less: "pass a smaller limit, filter by date_from and date_to, and page with cursor",
    route: Some(("GET", "/api/v1/runs/{id}/trades")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001","limit":50}"#,
    input: schema::<TradesArguments>,
    ask: trades_ask,
    cut: |answer, _| listed_by_columns(answer, "items"),
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BreakdownArguments {
    pub run_id: String,
    pub by: String,
    pub view: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub dte: Option<String>,
    pub weekday: Option<String>,
    pub month: Option<String>,
    pub side: Option<String>,
    pub leg: Option<String>,
    pub exit_reason: Option<String>,
    pub result: Option<String>,
}

fn breakdown_ask(value: Value) -> Result<Ask, ToolError> {
    let given: BreakdownArguments = arguments(value)?;
    let mut query = view_query(given.view);
    query.push(("by", given.by));
    for (name, value) in [
        ("date_from", given.date_from),
        ("date_to", given.date_to),
        ("dte", given.dte),
        ("weekday", given.weekday),
        ("month", given.month),
        ("side", given.side),
        ("leg", given.leg),
        ("exit_reason", given.exit_reason),
        ("result", given.result),
    ] {
        put(&mut query, name, value);
    }
    Ok(asked(run_path(&given.run_id, "/breakdown")?, query))
}

pub const GET_RUN_BREAKDOWN: Tool = Tool {
    name: "get_run_breakdown",
    title: "A run's breakdown",
    description: "A done run's trades grouped by one field (by), each group with its metrics, \
                  under the same filters as get_run_trades. Money is in paise.",
    less: "filter by date_from and date_to, or group by a field with fewer values",
    route: Some(("GET", "/api/v1/runs/{id}/breakdown")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001","by":"weekday"}"#,
    input: schema::<BreakdownArguments>,
    ask: breakdown_ask,
    cut: plain,
};

fn slippage_ask(value: Value) -> Result<Ask, ToolError> {
    let given: ViewArguments = arguments(value)?;
    Ok(asked(
        run_path(&given.run_id, "/slippage")?,
        view_query(given.view),
    ))
}

pub const GET_RUN_SLIPPAGE: Tool = Tool {
    name: "get_run_slippage",
    title: "A run's slippage",
    description: "What slippage cost a done run in one view, against fills at the touch. Money \
                  is in paise.",
    less: "this tool reads one view's slippage and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/runs/{id}/slippage")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<ViewArguments>,
    ask: slippage_ask,
    cut: plain,
};

fn adjustments_ask(value: Value) -> Result<Ask, ToolError> {
    let given: RunArguments = arguments(value)?;
    Ok(asked(run_path(&given.run_id, "/adjustments")?, Vec::new()))
}

pub const LIST_RUN_ADJUSTMENTS: Tool = Tool {
    name: "list_run_adjustments",
    title: "A run's adjustments",
    description: "The adjustments of a run, each a view the run tools take as view, with its \
                  settings and metrics.",
    less: "this tool lists one run's adjustments and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/runs/{id}/adjustments")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<RunArguments>,
    ask: adjustments_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareArguments {
    pub run_ids: Vec<String>,
    pub views: Option<BTreeMap<String, String>>,
}

fn compare_ask(value: Value) -> Result<Ask, ToolError> {
    let given: CompareArguments = arguments(value)?;
    if !(1..=MOST_COMPARED).contains(&given.run_ids.len()) {
        return Err(ToolError::BadArguments(format!(
            "run_ids holds 1 to {MOST_COMPARED} ids"
        )));
    }
    let run_ids = given
        .run_ids
        .iter()
        .map(|id| uuid_text("run_ids", id))
        .collect::<Result<Vec<_>, _>>()?;
    let mut views = BTreeMap::new();
    for (run, view) in given.views.unwrap_or_default() {
        views.insert(uuid_text("views", &run)?, view);
    }
    Ok(Ask::Route {
        method: Method::POST,
        path: "/api/v1/runs/compare".to_string(),
        query: Vec::new(),
        body: Some(json!({"run_ids": run_ids, "adjustments": views})),
    })
}

fn compare_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    for name in ["dates", "daily", "filtered", "only_in"] {
        if let Some(found) = body.get_mut(name) {
            *found = counted(found);
        }
    }
    Ok(body)
}

pub const COMPARE_RUNS: Tool = Tool {
    name: "compare_runs",
    title: "Compare runs",
    description: "One to six done runs side by side over the days they share: each one's \
                  metrics, the unknowns and the correlations of their daily results. Each run's \
                  view is in views, run id to view. It writes nothing.",
    less: "pass fewer run_ids",
    route: Some(("POST", "/api/v1/runs/compare")),
    example: r#"{"run_ids":["0190a0a0-0000-7000-8000-000000000001","0190a0a0-0000-7000-8000-000000000002"]}"#,
    input: schema::<CompareArguments>,
    ask: compare_ask,
    cut: compare_cut,
};

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/runs.rs"]
mod tests;

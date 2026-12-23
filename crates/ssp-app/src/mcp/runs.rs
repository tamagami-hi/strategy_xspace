use crate::mcp::cut::{counted, list, step};
use crate::mcp::headline::headed;
use crate::mcp::tools::{
    Answer, Ask, Tool, ToolError, arguments, asked, limited, newest_first, paged, plain, put,
    schema, uuid_text,
};
use crate::mcp::words::{CURSOR, RUN_ID, RUN_STATUSES, STRATEGY_ID, one_of, view_named};
use axum::http::Method;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MOST_RUNS: u32 = 25;
const MOST_COMPARED: usize = 6;
const PROGRESS_ROWS: [&str; 6] = [
    "charge_rows",
    "brokerage_rows",
    "lot_size_rows",
    "freeze_rows",
    "left_out",
    "refused_candles",
];
const LONG_METRICS: [&str; 3] = ["pnl_by_week", "pnl_by_month", "drawdowns_top5"];
const RUNS_LEFT_OUT: &str = "each run's other metrics, and why a null figure is unknown: \
                             get_run_metrics with view base; its settings: get_run";
const RUN_LEFT_OUT: &str = "job.progress.metrics, which metrics repeats; why a null metric is \
                            unknown: get_run_metrics with view base; which days were left out \
                            and why: get_run_daily";
const ADJUSTMENTS_LEFT_OUT: &str = "each view's other metrics, and why a null figure is unknown: \
                                    get_run_metrics with its adjustment_id as view";
const COMPARED_LEFT_OUT: &str = "the days, and each run's weeks, months and deepest drawdowns, \
                                 are counted: get_run_daily and get_run_metrics give them";

pub fn run_path(run_id: &str, tail: &str) -> Result<String, ToolError> {
    let id = uuid_text("run_id", run_id)?;
    Ok(format!("/api/v1/runs/{id}{tail}"))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListArguments {
    #[schemars(description = STRATEGY_ID)]
    pub strategy_id: Option<String>,
    #[schemars(description = "Only runs in this status.", extend("enum" = RUN_STATUSES))]
    pub status: Option<String>,
    #[schemars(
        description = "Only runs whose name, or whose strategy's name, holds this text, \
                              in any case."
    )]
    pub q: Option<String>,
    #[schemars(
        range(min = 1, max = MOST_RUNS),
        description = "Runs in the page, 1 to 25; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
    pub cursor: Option<String>,
}

fn list_ask(value: Value) -> Result<Ask, ToolError> {
    let given: ListArguments = arguments(value)?;
    one_of("status", given.status.as_deref(), &RUN_STATUSES)?;
    let mut query = newest_first();
    if let Some(id) = given.strategy_id {
        query.push(("strategy_id", uuid_text("strategy_id", &id)?));
    }
    put(&mut query, "status", given.status);
    put(&mut query, "q", given.q);
    paged(&mut query, given.limit, MOST_RUNS, given.cursor)?;
    Ok(asked("/api/v1/runs".to_string(), query))
}

pub const LIST_RUNS: Tool = Tool {
    name: "list_runs",
    title: "Your runs",
    description: "The caller's backtest runs, newest first, a page at a time, optionally of one \
                  strategy, in one status or by name: each with its dates, status, when it was \
                  made and finished, and its base view's headline metrics. Runs shared with \
                  the caller are in list_shared_runs, a sweep's trials in get_sweep_trials.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/runs")),
    example: r#"{"limit":10}"#,
    input: schema::<ListArguments>,
    ask: list_ask,
    cut: |answer, given| Ok(headed(plain(answer, given)?, RUNS_LEFT_OUT, None)),
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageArguments {
    #[schemars(
        range(min = 1, max = MOST_RUNS),
        description = "Runs in the page, 1 to 25; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
    pub cursor: Option<String>,
}

fn shared_ask(value: Value) -> Result<Ask, ToolError> {
    let given: PageArguments = arguments(value)?;
    let mut query = newest_first();
    paged(&mut query, given.limit, MOST_RUNS, given.cursor)?;
    Ok(asked("/api/v1/shared".to_string(), query))
}

pub const LIST_SHARED_RUNS: Tool = Tool {
    name: "list_shared_runs",
    title: "Runs shared with you",
    description: "Runs other users have shared with the caller, newest first by when each was \
                  shared, with their owner and base view's headline metrics. The run tools read \
                  each of them by its run_id.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/shared")),
    example: r#"{"limit":10}"#,
    input: schema::<PageArguments>,
    ask: shared_ask,
    cut: |answer, given| Ok(headed(plain(answer, given)?, RUNS_LEFT_OUT, None)),
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunArguments {
    #[schemars(description = RUN_ID)]
    pub run_id: String,
}

fn run_ask(value: Value) -> Result<Ask, ToolError> {
    let given: RunArguments = arguments(value)?;
    Ok(asked(run_path(&given.run_id, "")?, Vec::new()))
}

fn run_cut(answer: Answer, given: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, given)?;
    if let Some(progress) = body
        .get_mut("job")
        .and_then(|job| job.get_mut("progress"))
        .and_then(Value::as_object_mut)
    {
        progress.remove("metrics");
        for name in PROGRESS_ROWS {
            if let Some(rows) = progress.get_mut(name) {
                *rows = counted(rows);
            }
        }
    }
    body["left_out"] = json!(RUN_LEFT_OUT);
    Ok(body)
}

pub const GET_RUN: Tool = Tool {
    name: "get_run",
    title: "A run",
    description: "One run the caller owns or was shared: its strategy, dates, settings, status, \
                  job, analyses and its base view's metrics. Why a null metric is unknown is \
                  in get_run_metrics. The rows the job read are counted, not listed.",
    less: "this tool reads one run and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/runs/{id}")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<RunArguments>,
    ask: run_ask,
    cut: run_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdjustmentsArguments {
    #[schemars(description = RUN_ID)]
    pub run_id: String,
    #[schemars(
        range(min = 1, max = MOST_RUNS),
        description = "Adjustments to give, 1 to 25; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(
        range(min = 0),
        description = "Adjustments to skip: next_offset of the page before."
    )]
    pub offset: Option<u32>,
}

fn adjustments_ask(value: Value) -> Result<Ask, ToolError> {
    let given: AdjustmentsArguments = arguments(value)?;
    limited(given.limit, MOST_RUNS)?;
    Ok(asked(run_path(&given.run_id, "/adjustments")?, Vec::new()))
}

fn adjustments_cut(answer: Answer, given: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, given)?;
    let given: AdjustmentsArguments = arguments(given.clone())?;
    let limit = limited(given.limit, MOST_RUNS)?;
    let page = step(list(&body, "items"), given.offset, limit);
    body["items"] = Value::Array(page.kept);
    body["total"] = json!(page.total);
    body["next_offset"] = json!(page.next_offset);
    Ok(headed(body, ADJUSTMENTS_LEFT_OUT, None))
}

pub const LIST_RUN_ADJUSTMENTS: Tool = Tool {
    name: "list_run_adjustments",
    title: "A run's adjustments",
    description: "The adjustments of a run, oldest first, limit of them from offset: each a \
                  view the run tools take as view, with its settings and headline metrics. \
                  current_adjustment_id is the run's current view, null for base.",
    less: "pass a smaller limit and step with offset",
    route: Some(("GET", "/api/v1/runs/{id}/adjustments")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<AdjustmentsArguments>,
    ask: adjustments_ask,
    cut: adjustments_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareArguments {
    #[schemars(
        length(min = 1, max = MOST_COMPARED),
        description = "The runs' ids, 1 to 6 UUIDs, from list_runs or list_shared_runs."
    )]
    pub run_ids: Vec<String>,
    #[schemars(
        description = "The view to read a run in, by run id: base, or an adjustment's id from \
                       list_run_adjustments. A run not named here is read in its current view."
    )]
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
        let run = uuid_text("views", &run)?;
        if !run_ids.contains(&run) {
            let message = format!("views names {run}, which run_ids does not");
            return Err(ToolError::BadArguments(message));
        }
        view_named("each view in views", &view)?;
        views.insert(run, view);
    }
    Ok(Ask::Route {
        method: Method::POST,
        path: "/api/v1/runs/compare".to_string(),
        query: Vec::new(),
        body: Some(json!({"run_ids": run_ids, "adjustments": views})),
    })
}

fn compare_cut(answer: Answer, given: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, given)?;
    for name in ["dates", "daily", "filtered", "only_in"] {
        if let Some(found) = body.get_mut(name) {
            *found = counted(found);
        }
    }
    for run in body["runs"].as_array_mut().into_iter().flatten() {
        for name in LONG_METRICS {
            if let Some(value) = run["metrics"]
                .get_mut(name)
                .and_then(|metric| metric.get_mut("value"))
            {
                *value = counted(value);
            }
        }
    }
    body["left_out"] = json!(COMPARED_LEFT_OUT);
    Ok(body)
}

pub const COMPARE_RUNS: Tool = Tool {
    name: "compare_runs",
    title: "Compare runs",
    description: "One to six done runs side by side: each one's metrics over its own whole \
                  range, so runs of different dates are not like for like, with why a null one \
                  is unknown, and the correlations of their daily results over the days both \
                  hold. views reads a run in base or in an adjustment. It writes nothing.",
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

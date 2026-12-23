use crate::mcp::cut::{columns, list};
use crate::mcp::tools::{
    Answer, Ask, Query, Tool, ToolError, arguments, asked, limited, paged, plain, put, schema,
    uuid_text,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

const MOST_SWEEPS: u32 = 25;
const MOST_ANALYSES: u32 = 50;
const MOST_JOBS: u32 = 50;
const MOST_TABLE_ROWS: u32 = 200;
const ORDERS: [&str; 3] = ["oldest", "newest", "finished"];

fn sweep_path(sweep_id: &str, tail: &str) -> Result<String, ToolError> {
    let id = uuid_text("sweep_id", sweep_id)?;
    Ok(format!("/api/v1/sweeps/{id}{tail}"))
}

fn analysis_path(analysis_id: &str, tail: &str) -> Result<String, ToolError> {
    let id = uuid_text("analysis_id", analysis_id)?;
    Ok(format!("/api/v1/analyses/{id}{tail}"))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SweepsArguments {
    pub strategy_id: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

fn sweeps_ask(value: Value) -> Result<Ask, ToolError> {
    let given: SweepsArguments = arguments(value)?;
    let mut query = Vec::new();
    if let Some(id) = given.strategy_id {
        query.push(("strategy_id", uuid_text("strategy_id", &id)?));
    }
    paged(&mut query, given.limit, MOST_SWEEPS, given.cursor)?;
    Ok(asked("/api/v1/sweeps".to_string(), query))
}

pub const LIST_SWEEPS: Tool = Tool {
    name: "list_sweeps",
    title: "Your sweeps",
    description: "The caller's parameter sweeps, newest first, a page at a time, optionally of \
                  one strategy. Each trial of a sweep is a run the run tools read.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/sweeps")),
    example: r#"{"limit":10}"#,
    input: schema::<SweepsArguments>,
    ask: sweeps_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SweepArguments {
    pub sweep_id: String,
}

fn sweep_ask(value: Value) -> Result<Ask, ToolError> {
    let given: SweepArguments = arguments(value)?;
    Ok(asked(sweep_path(&given.sweep_id, "")?, Vec::new()))
}

pub const GET_SWEEP: Tool = Tool {
    name: "get_sweep",
    title: "A sweep",
    description: "One of the caller's sweeps: its parameters, objective, progress and best \
                  trial. Its trials are in get_sweep_trials.",
    less: "this tool reads one sweep and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/sweeps/{id}")),
    example: r#"{"sweep_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<SweepArguments>,
    ask: sweep_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrialsArguments {
    pub sweep_id: String,
    pub sort: Option<String>,
    pub order: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

fn trials_ask(value: Value) -> Result<Ask, ToolError> {
    let given: TrialsArguments = arguments(value)?;
    let mut query = Vec::new();
    put(&mut query, "sort", given.sort);
    put(&mut query, "order", given.order);
    paged(&mut query, given.limit, MOST_SWEEPS, given.cursor)?;
    Ok(asked(sweep_path(&given.sweep_id, "/trials")?, query))
}

pub const GET_SWEEP_TRIALS: Tool = Tool {
    name: "get_sweep_trials",
    title: "A sweep's trials",
    description: "A sweep's trials with their parameters and metrics, sorted by a metric, a page \
                  at a time. Each trial's run_id reads with the run tools.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/sweeps/{id}/trials")),
    example: r#"{"sweep_id":"0190a0a0-0000-7000-8000-000000000001","sort":"net_pnl","order":"desc"}"#,
    input: schema::<TrialsArguments>,
    ask: trials_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SurfaceArguments {
    pub sweep_id: String,
    pub x: String,
    pub y: String,
    pub metric: String,
}

fn surface_ask(value: Value) -> Result<Ask, ToolError> {
    let given: SurfaceArguments = arguments(value)?;
    let query = vec![("x", given.x), ("y", given.y), ("metric", given.metric)];
    Ok(asked(sweep_path(&given.sweep_id, "/surface")?, query))
}

pub const GET_SWEEP_SURFACE: Tool = Tool {
    name: "get_sweep_surface",
    title: "A sweep's surface",
    description: "One metric of a sweep over two of its parameters, x and y: the grid of values \
                  a heat map would draw.",
    less: "choose x and y with fewer values",
    route: Some(("GET", "/api/v1/sweeps/{id}/surface")),
    example: r#"{"sweep_id":"0190a0a0-0000-7000-8000-000000000001","x":"stop","y":"target","metric":"net_pnl"}"#,
    input: schema::<SurfaceArguments>,
    ask: surface_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnalysesArguments {
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

fn analyses_ask(value: Value) -> Result<Ask, ToolError> {
    let given: AnalysesArguments = arguments(value)?;
    let mut query = Vec::new();
    paged(&mut query, given.limit, MOST_ANALYSES, given.cursor)?;
    Ok(asked("/api/v1/analyses".to_string(), query))
}

pub const LIST_ANALYSES: Tool = Tool {
    name: "list_analyses",
    title: "Your analyses",
    description: "The analyses of the caller's runs and sweeps, and of runs shared with them, \
                  newest first, a page at a time.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/analyses")),
    example: r#"{"limit":10}"#,
    input: schema::<AnalysesArguments>,
    ask: analyses_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnalysisArguments {
    pub analysis_id: String,
}

fn analysis_ask(value: Value) -> Result<Ask, ToolError> {
    let given: AnalysisArguments = arguments(value)?;
    Ok(asked(analysis_path(&given.analysis_id, "")?, Vec::new()))
}

pub const GET_ANALYSIS: Tool = Tool {
    name: "get_analysis",
    title: "An analysis",
    description: "One analysis: its kind, subject, status and the tables it made. Its findings \
                  are in get_analysis_report.",
    less: "this tool reads one analysis and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/analyses/{id}")),
    example: r#"{"analysis_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<AnalysisArguments>,
    ask: analysis_ask,
    cut: plain,
};

fn report_ask(value: Value) -> Result<Ask, ToolError> {
    let given: AnalysisArguments = arguments(value)?;
    Ok(asked(
        analysis_path(&given.analysis_id, "/report")?,
        Vec::new(),
    ))
}

pub const GET_ANALYSIS_REPORT: Tool = Tool {
    name: "get_analysis_report",
    title: "An analysis's report",
    description: "A done analysis's findings, each item with its value, and what failed or is \
                  missing and why.",
    less: "this tool reads one report and takes nothing to shorten it",
    route: Some(("GET", "/api/v1/analyses/{id}/report")),
    example: r#"{"analysis_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<AnalysisArguments>,
    ask: report_ask,
    cut: plain,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TableArguments {
    pub analysis_id: String,
    pub name: String,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
}

fn table_ask(value: Value) -> Result<Ask, ToolError> {
    let given: TableArguments = arguments(value)?;
    let plain_name = !given.name.is_empty()
        && given
            .name
            .chars()
            .all(|each| each.is_ascii_alphanumeric() || each == '_' || each == '-');
    if !plain_name {
        return Err(ToolError::BadArguments(
            "name is a table's name as get_analysis lists it".to_string(),
        ));
    }
    limited(given.limit, MOST_TABLE_ROWS)?;
    let path = analysis_path(&given.analysis_id, &format!("/tables/{}", given.name))?;
    Ok(asked(path, Vec::new()))
}

fn table_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let body = plain(answer, asked)?;
    let rows = list(&body, "rows");
    let given: TableArguments = arguments(asked.clone())?;
    let offset = given.offset.unwrap_or(0) as usize;
    let limit = limited(given.limit, MOST_TABLE_ROWS)? as usize;
    let kept: Vec<Value> = rows.iter().skip(offset).take(limit).cloned().collect();
    let end = offset.saturating_add(kept.len());
    let next = (end < rows.len()).then_some(end);
    Ok(json!({
        "name": body["name"],
        "rows": columns(&kept),
        "total": rows.len(),
        "next_offset": next,
    }))
}

pub const GET_ANALYSIS_TABLE: Tool = Tool {
    name: "get_analysis_table",
    title: "An analysis's table",
    description: "Rows offset to offset plus limit of one table a done analysis made, as columns \
                  and rows, with the table's total rows and the next offset.",
    less: "pass a smaller limit and step with offset",
    route: Some(("GET", "/api/v1/analyses/{id}/tables/{name}")),
    example: r#"{"analysis_id":"0190a0a0-0000-7000-8000-000000000001","name":"days","limit":50}"#,
    input: schema::<TableArguments>,
    ask: table_ask,
    cut: table_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobsArguments {
    pub status: Option<String>,
    pub order: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

fn jobs_ask(value: Value) -> Result<Ask, ToolError> {
    let given: JobsArguments = arguments(value)?;
    if let Some(order) = &given.order
        && !ORDERS.contains(&order.as_str())
    {
        return Err(ToolError::BadArguments(
            "order is oldest, newest or finished".to_string(),
        ));
    }
    let mut query: Query = Vec::new();
    put(&mut query, "status", given.status);
    put(&mut query, "order", given.order);
    paged(&mut query, given.limit, MOST_JOBS, given.cursor)?;
    Ok(asked("/api/v1/jobs".to_string(), query))
}

pub const LIST_JOBS: Tool = Tool {
    name: "list_jobs",
    title: "Your jobs",
    description: "The caller's queued, running and finished jobs (runs, sweeps, analyses), a \
                  page at a time, oldest, newest or most recently finished first.",
    less: "pass a smaller limit, a status, and page with cursor",
    route: Some(("GET", "/api/v1/jobs")),
    example: r#"{"status":"running"}"#,
    input: schema::<JobsArguments>,
    ask: jobs_ask,
    cut: plain,
};

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/research.rs"]
mod tests;

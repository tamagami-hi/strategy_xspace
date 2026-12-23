use crate::mcp::cut::{columns, list, only, step};
use crate::mcp::headline::each_item;
use crate::mcp::tools::{
    Answer, Ask, Query, Tool, ToolError, arguments, asked, limited, paged, plain, put, schema,
    uuid_text,
};
use crate::mcp::words::{ANALYSIS_ID, CURSOR, JOB_ORDERS, JOB_STATUSES, each_of, one_of};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

const MOST_ANALYSES: u32 = 50;
const MOST_JOBS: u32 = 50;
const MOST_TABLE_ROWS: u32 = 200;
const PROGRESS: [&str; 6] = [
    "days_done",
    "days_total",
    "days_traded",
    "trials_done",
    "trials_total",
    "trials_running",
];
const JOBS_LEFT_OUT: &str = "the rest of each job's progress, such as the rows it read: get_run \
                             gives a run's, with its results";

fn analysis_path(analysis_id: &str, tail: &str) -> Result<String, ToolError> {
    let id = uuid_text("analysis_id", analysis_id)?;
    Ok(format!("/api/v1/analyses/{id}{tail}"))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnalysesArguments {
    #[schemars(
        range(min = 1, max = MOST_ANALYSES),
        description = "Analyses in the page, 1 to 50; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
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
    #[schemars(description = ANALYSIS_ID)]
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
    #[schemars(description = ANALYSIS_ID)]
    pub analysis_id: String,
    #[schemars(description = "The table's name, one get_analysis lists in tables.")]
    pub name: String,
    #[schemars(
        range(min = 0),
        description = "Rows to skip: next_offset of the page before."
    )]
    pub offset: Option<u32>,
    #[schemars(
        range(min = 1, max = MOST_TABLE_ROWS),
        description = "Rows to give, 1 to 200; 20 when left out."
    )]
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
    let given: TableArguments = arguments(asked.clone())?;
    let limit = limited(given.limit, MOST_TABLE_ROWS)?;
    let page = step(list(&body, "rows"), given.offset, limit);
    Ok(json!({
        "name": body["name"],
        "rows": columns(&page.kept),
        "total": page.total,
        "next_offset": page.next_offset,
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
    #[schemars(
        description = "Only jobs in these statuses, comma-separated: queued, claimed, running, \
                       done, failed, cancelled."
    )]
    pub status: Option<String>,
    #[schemars(
        description = "oldest, when left out, or newest, by when each job was made; finished \
                       gives the last to finish first.",
        extend("enum" = JOB_ORDERS)
    )]
    pub order: Option<String>,
    #[schemars(
        range(min = 1, max = MOST_JOBS),
        description = "Jobs in the page, 1 to 50; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
    pub cursor: Option<String>,
}

fn jobs_ask(value: Value) -> Result<Ask, ToolError> {
    let given: JobsArguments = arguments(value)?;
    each_of("status", given.status.as_deref(), &JOB_STATUSES)?;
    one_of("order", given.order.as_deref(), &JOB_ORDERS)?;
    let mut query: Query = Vec::new();
    put(&mut query, "status", given.status);
    put(&mut query, "order", given.order);
    paged(&mut query, given.limit, MOST_JOBS, given.cursor)?;
    Ok(asked("/api/v1/jobs".to_string(), query))
}

fn jobs_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let body = plain(answer, asked)?;
    Ok(each_item(body, JOBS_LEFT_OUT, |job| {
        job["progress"] = only(&job["progress"], &PROGRESS);
    }))
}

pub const LIST_JOBS: Tool = Tool {
    name: "list_jobs",
    title: "Your jobs",
    description: "The caller's queued, running and finished jobs (runs, sweeps, analyses), a \
                  page at a time, oldest first unless order says otherwise: each with what it is of, \
                  its status, its times, how far it is and why it failed.",
    less: "pass a smaller limit, a status, and page with cursor",
    route: Some(("GET", "/api/v1/jobs")),
    example: r#"{"status":"running"}"#,
    input: schema::<JobsArguments>,
    ask: jobs_ask,
    cut: jobs_cut,
};

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/research.rs"]
mod tests;

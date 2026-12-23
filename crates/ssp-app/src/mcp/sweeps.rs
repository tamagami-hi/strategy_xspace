use crate::mcp::cut::{columns, list, only, step};
use crate::mcp::headline::{each_item, headed, headline, one_metric};
use crate::mcp::tools::{
    Answer, Ask, Query, Tool, ToolError, arguments, asked, limited_or, newest_first, paged, plain,
    put, schema, uuid_text,
};
use crate::mcp::words::{
    self, CURSOR, DIRECTIONS, STRATEGY_ID, SWEEP_ID, TRIAL_INDEX, metrics, one_of, trial_sorts,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

const MOST_SWEEPS: u32 = 25;
const MOST_TRIALS: u32 = 25;
const MOST_P_VALUES: u32 = 200;
const RANGE: [&str; 5] = ["name", "date_from", "date_to", "data_mode", "bar_timeframe"];
const WINDOW_FIGURES: [(&str, &str, &str); 4] = [
    (
        "deflated_sharpe_probability",
        "deflated_sharpe",
        "/probability",
    ),
    ("pbo", "pbo", "/pbo"),
    ("out_of_sample_loss", "out_of_sample_loss", ""),
    ("degradation_slope", "degradation", "/slope"),
];
const SWEEPS_LEFT_OUT: &str = "each best trial's other metrics, and why a null figure is unknown: \
                               get_run_metrics with its run_id; how each sweep was run and its \
                               validation: get_sweep";
const TRIALS_LEFT_OUT: &str = "each trial's other metrics, and why a null figure is unknown: \
                               get_run_metrics with its run_id. A metric in sort is in every row";
const SWEEP_LEFT_OUT: &str = "the best trial's other metrics, and why a null figure is unknown: \
                              get_run_metrics with its run_id; the other trials' adjusted \
                              p-values: this tool with p_values true";
const WINDOWS_LEFT_OUT: &str = "the best trial's other metrics, and why a null figure is unknown: \
                                get_run_metrics with its run_id; a window's other figures: this \
                                tool with window; its trials' adjusted p-values: window with \
                                p_values true";
const NO_FIGURES: &str = "this sweep has no validation figures: they are worked out when it ends";

fn sweep_path(sweep_id: &str, tail: &str) -> Result<String, ToolError> {
    let id = uuid_text("sweep_id", sweep_id)?;
    Ok(format!("/api/v1/sweeps/{id}{tail}"))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SweepsArguments {
    #[schemars(description = STRATEGY_ID)]
    pub strategy_id: Option<String>,
    #[schemars(
        range(min = 1, max = MOST_SWEEPS),
        description = "Sweeps in the page, 1 to 25; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
    pub cursor: Option<String>,
}

fn sweeps_ask(value: Value) -> Result<Ask, ToolError> {
    let given: SweepsArguments = arguments(value)?;
    let mut query = newest_first();
    if let Some(id) = given.strategy_id {
        query.push(("strategy_id", uuid_text("strategy_id", &id)?));
    }
    paged(&mut query, given.limit, MOST_SWEEPS, given.cursor)?;
    Ok(asked("/api/v1/sweeps".to_string(), query))
}

fn sweeps_cut(answer: Answer, given: &Value) -> Result<Value, ToolError> {
    let body = plain(answer, given)?;
    Ok(each_item(body, SWEEPS_LEFT_OUT, |sweep| {
        sweep["run_fields"] = only(&sweep["run_fields"], &RANGE);
        if sweep["best_trial"].is_object() {
            let objective = sweep["objective"].as_str().unwrap_or_default();
            let kept = one_metric(&sweep["best_trial"]["metrics"], objective);
            sweep["best_trial"]["metrics"] = kept;
        }
    }))
}

pub const LIST_SWEEPS: Tool = Tool {
    name: "list_sweeps",
    title: "Your sweeps",
    description: "The caller's parameter sweeps, newest first, a page at a time, optionally of \
                  one strategy: each with its range, parameters, objective, status, times and \
                  its best trial's value of the objective. get_sweep reads one, and each trial \
                  is a run the run tools read.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/sweeps")),
    example: r#"{"limit":10}"#,
    input: schema::<SweepsArguments>,
    ask: sweeps_ask,
    cut: sweeps_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SweepArguments {
    #[schemars(description = SWEEP_ID)]
    pub sweep_id: String,
    #[schemars(
        range(min = 0),
        description = "A walk-forward's window, counted from 0, to read its figures whole."
    )]
    pub window: Option<u32>,
    #[schemars(
        description = "true for every trial's adjusted p-values in place of the sweep, limit \
                       rows from offset."
    )]
    pub p_values: Option<bool>,
    #[schemars(
        range(min = 1, max = MOST_P_VALUES),
        description = "With p_values, the rows to give, 1 to 200; 200 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(
        range(min = 0),
        description = "With p_values, the rows to skip: next_offset of the page before."
    )]
    pub offset: Option<u32>,
}

fn sweep_ask(value: Value) -> Result<Ask, ToolError> {
    let given: SweepArguments = arguments(value)?;
    limited_or(given.limit, MOST_P_VALUES, MOST_P_VALUES)?;
    Ok(asked(sweep_path(&given.sweep_id, "")?, Vec::new()))
}

fn windows_named(scopes: &[Value]) -> ToolError {
    ToolError::BadArguments(match scopes {
        [] => NO_FIGURES.to_string(),
        [one] if one["window"].is_null() => {
            "this sweep has no windows: leave window out".to_string()
        }
        several => format!("window is from 0 to {}", several.len() - 1),
    })
}

fn chosen(scopes: &[Value], window: Option<u32>) -> Result<Vec<Value>, ToolError> {
    let Some(window) = window else {
        return Ok(scopes.to_vec());
    };
    let found = scopes.iter().find(|scope| scope["window"] == window);
    let found = found.ok_or_else(|| windows_named(scopes))?;
    Ok(vec![found.clone()])
}

fn p_values(sweep: &Value, scopes: &[Value], given: &SweepArguments) -> Result<Value, ToolError> {
    let [scope] = scopes else {
        return Err(windows_named(scopes));
    };
    let mut figure = scope["adjusted_p_values"].clone();
    let limit = limited_or(given.limit, MOST_P_VALUES, MOST_P_VALUES)?;
    let page = step(list(&figure, "value"), given.offset, limit);
    if figure["value"].is_array() {
        figure["value"] = columns(&page.kept);
    }
    Ok(json!({
        "sweep_id": sweep["id"],
        "window": scope["window"],
        "best": scope["best"],
        "adjusted_p_values": figure,
        "total": page.total,
        "next_offset": page.next_offset,
    }))
}

fn with_the_best_s_p_values(scope: &Value) -> Value {
    let tested = list(&scope["adjusted_p_values"], "value");
    if tested.is_empty() {
        return scope.clone();
    }
    let best = &scope["best"]["trial_index"];
    let of_best = tested.iter().find(|row| &row["trial_index"] == best);
    let mut kept = scope.clone();
    kept["adjusted_p_values"]["value"] = json!({"count": tested.len(), "best_trial": of_best});
    kept
}

fn window_row(scope: &Value) -> Value {
    let mut row = json!({
        "window": scope["window"],
        "trials_total": scope["trials_total"],
        "sessions": scope["sessions"],
        "best_trial": scope["best"]["trial_index"],
        "objective_value": scope["best"]["objective_value"],
    });
    let mut unknown = Map::new();
    for (name, figure, at) in WINDOW_FIGURES {
        let held = &scope[figure];
        row[name] = held["value"].pointer(at).cloned().unwrap_or(Value::Null);
        if held["value"].is_null() {
            unknown.insert(figure.to_string(), held["unknown"].clone());
        }
    }
    row["unknown"] = Value::Object(unknown);
    row
}

fn sweep_cut(answer: Answer, given: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, given)?;
    let given: SweepArguments = arguments(given.clone())?;
    let scopes = chosen(list(&body["validation"], "scopes"), given.window)?;
    if given.p_values == Some(true) {
        return p_values(&body, &scopes, &given);
    }
    if body["best_trial"].is_object() {
        let objective = body["objective"].as_str();
        let kept = headline(&body["best_trial"]["metrics"], objective);
        body["best_trial"]["metrics"] = kept;
    }
    let (shown, left_out) = match scopes.as_slice() {
        [] => (json!([]), SWEEP_LEFT_OUT),
        [one] => (json!([with_the_best_s_p_values(one)]), SWEEP_LEFT_OUT),
        several => {
            let rows: Vec<Value> = several.iter().map(window_row).collect();
            (columns(&rows), WINDOWS_LEFT_OUT)
        }
    };
    if body["validation"].is_object() {
        body["validation"]["scopes"] = shown;
    }
    body["left_out"] = json!(left_out);
    Ok(body)
}

pub const GET_SWEEP: Tool = Tool {
    name: "get_sweep",
    title: "A sweep",
    description: "One of the caller's sweeps: its parameters, objective, progress, best trial \
                  and validation, the figures that say whether the best trial is real, null \
                  until the sweep ends. A walk-forward gives one row a window; window gives one \
                  whole. Its trials are in get_sweep_trials.",
    less: "pass window for one window's figures, or a smaller limit with p_values",
    route: Some(("GET", "/api/v1/sweeps/{id}")),
    example: r#"{"sweep_id":"0190a0a0-0000-7000-8000-000000000001"}"#,
    input: schema::<SweepArguments>,
    ask: sweep_ask,
    cut: sweep_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrialsArguments {
    #[schemars(description = SWEEP_ID)]
    pub sweep_id: String,
    #[schemars(
        description = "What to sort by: trial_index, when left out, or a metric.",
        extend("enum" = trial_sorts())
    )]
    pub sort: Option<String>,
    #[schemars(
        description = "asc, when left out, or desc.",
        extend("enum" = DIRECTIONS)
    )]
    pub order: Option<String>,
    #[schemars(
        range(min = 1, max = MOST_TRIALS),
        description = "Trials in the page, 1 to 25; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
    pub cursor: Option<String>,
}

fn trials_ask(value: Value) -> Result<Ask, ToolError> {
    let given: TrialsArguments = arguments(value)?;
    one_of("sort", given.sort.as_deref(), &trial_sorts())?;
    one_of("order", given.order.as_deref(), &DIRECTIONS)?;
    let mut query: Query = Vec::new();
    put(&mut query, "sort", given.sort);
    put(&mut query, "order", given.order);
    paged(&mut query, given.limit, MOST_TRIALS, given.cursor)?;
    Ok(asked(sweep_path(&given.sweep_id, "/trials")?, query))
}

fn trials_cut(answer: Answer, given: &Value) -> Result<Value, ToolError> {
    let body = plain(answer, given)?;
    let sorted = given["sort"].as_str().filter(|sort| *sort != TRIAL_INDEX);
    Ok(headed(body, TRIALS_LEFT_OUT, sorted))
}

pub const GET_SWEEP_TRIALS: Tool = Tool {
    name: "get_sweep_trials",
    title: "A sweep's trials",
    description: "A sweep's trials with their parameters and headline metrics, and the metric \
                  they are sorted by, a page at a time. Each trial's run_id reads with the run \
                  tools.",
    less: "pass a smaller limit and page with cursor",
    route: Some(("GET", "/api/v1/sweeps/{id}/trials")),
    example: r#"{"sweep_id":"0190a0a0-0000-7000-8000-000000000001","sort":"net_pnl","order":"desc"}"#,
    input: schema::<TrialsArguments>,
    ask: trials_ask,
    cut: trials_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SurfaceArguments {
    #[schemars(description = SWEEP_ID)]
    pub sweep_id: String,
    #[schemars(description = "The parameter across, by its name in the sweep's parameters.")]
    pub x: String,
    #[schemars(description = "Another parameter, down, by its name in the sweep's parameters.")]
    pub y: String,
    #[schemars(
        description = "The metric in each cell.",
        extend("enum" = words::metrics())
    )]
    pub metric: String,
}

fn surface_ask(value: Value) -> Result<Ask, ToolError> {
    let given: SurfaceArguments = arguments(value)?;
    one_of("metric", Some(&given.metric), &metrics())?;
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

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/sweeps.rs"]
mod tests;

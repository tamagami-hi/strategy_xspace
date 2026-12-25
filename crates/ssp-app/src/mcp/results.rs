use crate::mcp::left_out::{daily_cut, trades_cut};
use crate::mcp::runs::run_path;
use crate::mcp::tools::{
    Ask, Query, Tool, ToolError, arguments, asked, checked_date, paged, plain, put, schema,
};
use crate::mcp::words::{
    CURSOR, DATE_FROM, DATE_TO, DIRECTIONS, DTE, EXIT_REASON, GROUPS, LEG, MONTH, ON_WEEKDAYS,
    RESULT, RESULTS, RUN_ID, SIDE, SIDES, TRADE_SORTS, VIEW, WEEKDAYS, each_of, exit_reasons,
    one_of, view_named,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

const MOST_TRADES: u32 = 80;

fn view_query(view: Option<String>) -> Result<Query, ToolError> {
    if let Some(view) = &view {
        view_named("view", view)?;
    }
    let mut query = Vec::new();
    put(&mut query, "adjustment", view);
    Ok(query)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewArguments {
    #[schemars(description = RUN_ID)]
    pub run_id: String,
    #[schemars(description = VIEW)]
    pub view: Option<String>,
}

fn metrics_ask(value: Value) -> Result<Ask, ToolError> {
    let given: ViewArguments = arguments(value)?;
    Ok(asked(
        run_path(&given.run_id, "/metrics")?,
        view_query(given.view)?,
    ))
}

pub const GET_RUN_METRICS: Tool = Tool {
    name: "get_run_metrics",
    title: "A run's metrics",
    description: "A done run's metrics whole for one view, and in unknown, why each unknown \
                  figure is unknown: metrics gives a figure's places in causes. Money is in \
                  paise; null is unknown, never zero.",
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
    #[schemars(description = RUN_ID)]
    pub run_id: String,
    #[schemars(description = VIEW)]
    pub view: Option<String>,
    #[schemars(description = DATE_FROM)]
    pub date_from: String,
    #[schemars(description = DATE_TO)]
    pub date_to: String,
    #[schemars(description = DTE)]
    pub dte: Option<String>,
    #[schemars(description = ON_WEEKDAYS)]
    pub weekday: Option<String>,
}

fn daily_ask(value: Value) -> Result<Ask, ToolError> {
    let given: DailyArguments = arguments(value)?;
    checked_date("date_from", &given.date_from)?;
    checked_date("date_to", &given.date_to)?;
    each_of("weekday", given.weekday.as_deref(), &WEEKDAYS)?;
    let mut query = view_query(given.view)?;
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
                  rows, optionally only some days to expiry or weekdays; a row's left_out is why \
                  the run did not count that day, and last_trades how many of its exits were \
                  priced at their contract's last price in the data, which holds no later one. not_run holds the days its data left out and \
                  left_out_cycles the positions left out for an exit with no price, at most the \
                  first 5 in the range. About a year fits in one answer. Money is in paise.",
    less: "ask for a shorter range between date_from and date_to: about a year fits",
    route: Some(("GET", "/api/v1/runs/{id}/daily")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001","date_from":"2026-09-01","date_to":"2026-09-30"}"#,
    input: schema::<DailyArguments>,
    ask: daily_ask,
    cut: daily_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TradesArguments {
    #[schemars(description = RUN_ID)]
    pub run_id: String,
    #[schemars(description = VIEW)]
    pub view: Option<String>,
    #[schemars(description = DATE_FROM)]
    pub date_from: Option<String>,
    #[schemars(description = DATE_TO)]
    pub date_to: Option<String>,
    #[schemars(description = DTE)]
    pub dte: Option<String>,
    #[schemars(description = ON_WEEKDAYS)]
    pub weekday: Option<String>,
    #[schemars(description = MONTH)]
    pub month: Option<String>,
    #[schemars(description = SIDE, extend("enum" = SIDES))]
    pub side: Option<String>,
    #[schemars(description = LEG)]
    pub leg: Option<String>,
    #[schemars(description = EXIT_REASON, extend("enum" = exit_reasons()))]
    pub exit_reason: Option<String>,
    #[schemars(description = RESULT, extend("enum" = RESULTS))]
    pub result: Option<String>,
    #[schemars(
        description = "What to sort by: entry_ts when left out.",
        extend("enum" = TRADE_SORTS)
    )]
    pub sort: Option<String>,
    #[schemars(description = "asc, when left out, or desc.", extend("enum" = DIRECTIONS))]
    pub order: Option<String>,
    #[schemars(
        range(min = 1, max = MOST_TRADES),
        description = "Trades in the page, 1 to 80; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
    pub cursor: Option<String>,
}

struct Filters {
    date_from: Option<String>,
    date_to: Option<String>,
    dte: Option<String>,
    weekday: Option<String>,
    month: Option<String>,
    side: Option<String>,
    leg: Option<String>,
    exit_reason: Option<String>,
    result: Option<String>,
}

impl Filters {
    fn put(self, query: &mut Query) -> Result<(), ToolError> {
        each_of("weekday", self.weekday.as_deref(), &WEEKDAYS)?;
        one_of("side", self.side.as_deref(), &SIDES)?;
        one_of("exit_reason", self.exit_reason.as_deref(), &exit_reasons())?;
        one_of("result", self.result.as_deref(), &RESULTS)?;
        for (name, value) in [
            ("date_from", self.date_from),
            ("date_to", self.date_to),
            ("dte", self.dte),
            ("weekday", self.weekday),
            ("month", self.month),
            ("side", self.side),
            ("leg", self.leg),
            ("exit_reason", self.exit_reason),
            ("result", self.result),
        ] {
            put(query, name, value);
        }
        Ok(())
    }
}

fn trades_ask(value: Value) -> Result<Ask, ToolError> {
    let given: TradesArguments = arguments(value)?;
    one_of("sort", given.sort.as_deref(), &TRADE_SORTS)?;
    one_of("order", given.order.as_deref(), &DIRECTIONS)?;
    let mut query = view_query(given.view)?;
    let filters = Filters {
        date_from: given.date_from,
        date_to: given.date_to,
        dte: given.dte,
        weekday: given.weekday,
        month: given.month,
        side: given.side,
        leg: given.leg,
        exit_reason: given.exit_reason,
        result: given.result,
    };
    filters.put(&mut query)?;
    put(&mut query, "sort", given.sort);
    put(&mut query, "order", given.order);
    paged(&mut query, given.limit, MOST_TRADES, given.cursor)?;
    Ok(asked(run_path(&given.run_id, "/trades")?, query))
}

pub const GET_RUN_TRADES: Tool = Tool {
    name: "get_run_trades",
    title: "A run's trades",
    description: "A done run's trades as columns and rows, one row for each leg's entry and \
                  exit, filtered by date, days to expiry, weekday, month, side, leg, exit \
                  reason or result, a page at a time. left_out_trades holds at most the first \
                  5, in the dates asked, whose position is in no figure. Money is in paise.",
    less: "pass a smaller limit, filter by date_from and date_to, and page with cursor",
    route: Some(("GET", "/api/v1/runs/{id}/trades")),
    example: r#"{"run_id":"0190a0a0-0000-7000-8000-000000000001","limit":50}"#,
    input: schema::<TradesArguments>,
    ask: trades_ask,
    cut: trades_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BreakdownArguments {
    #[schemars(description = RUN_ID)]
    pub run_id: String,
    #[schemars(description = "What to group the trades by.", extend("enum" = GROUPS))]
    pub by: String,
    #[schemars(description = VIEW)]
    pub view: Option<String>,
    #[schemars(description = DATE_FROM)]
    pub date_from: Option<String>,
    #[schemars(description = DATE_TO)]
    pub date_to: Option<String>,
    #[schemars(description = DTE)]
    pub dte: Option<String>,
    #[schemars(description = ON_WEEKDAYS)]
    pub weekday: Option<String>,
    #[schemars(description = MONTH)]
    pub month: Option<String>,
    #[schemars(description = SIDE, extend("enum" = SIDES))]
    pub side: Option<String>,
    #[schemars(description = LEG)]
    pub leg: Option<String>,
    #[schemars(description = EXIT_REASON, extend("enum" = exit_reasons()))]
    pub exit_reason: Option<String>,
    #[schemars(description = RESULT, extend("enum" = RESULTS))]
    pub result: Option<String>,
}

fn breakdown_ask(value: Value) -> Result<Ask, ToolError> {
    let given: BreakdownArguments = arguments(value)?;
    one_of("by", Some(&given.by), &GROUPS)?;
    let mut query = view_query(given.view)?;
    query.push(("by", given.by));
    let filters = Filters {
        date_from: given.date_from,
        date_to: given.date_to,
        dte: given.dte,
        weekday: given.weekday,
        month: given.month,
        side: given.side,
        leg: given.leg,
        exit_reason: given.exit_reason,
        result: given.result,
    };
    filters.put(&mut query)?;
    Ok(asked(run_path(&given.run_id, "/breakdown")?, query))
}

pub const GET_RUN_BREAKDOWN: Tool = Tool {
    name: "get_run_breakdown",
    title: "A run's breakdown",
    description: "A done run's trades grouped by one field (by), each group with its net \
                  profit, win rate and best and worst trade, under the same filters as \
                  get_run_trades. It counts legs, where a run's metrics may count positions. \
                  Money is in paise.",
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
        view_query(given.view)?,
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

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/results.rs"]
mod tests;

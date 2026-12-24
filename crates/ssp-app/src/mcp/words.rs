use crate::mcp::tools::ToolError;
use ssp_core::instrument::Kind;
use ssp_core::metrics::objective::OBJECTIVES;
use ssp_core::results::fills::FillReason;

pub const RUN_STATUSES: [&str; 5] = ["queued", "running", "done", "failed", "cancelled"];
pub const JOB_STATUSES: [&str; 6] = [
    "queued",
    "claimed",
    "running",
    "done",
    "failed",
    "cancelled",
];
pub const JOB_ORDERS: [&str; 3] = ["oldest", "newest", "finished"];
pub const DIRECTIONS: [&str; 2] = ["asc", "desc"];
pub const SIDES: [&str; 2] = ["buy", "sell"];
pub const RESULTS: [&str; 2] = ["win", "loss"];
pub const TRADE_SORTS: [&str; 4] = ["entry_ts", "net_pnl", "mae", "mfe"];
pub const WEEKDAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
pub const TIMEFRAMES: [&str; 8] = ["1m", "3m", "5m", "10m", "15m", "30m", "60m", "1d"];
pub const UNDERLYING_KINDS: [&str; 2] = ["index", "stock"];
pub const SOURCES: [&str; 2] = ["seconds", "minutes"];
pub const BAR_SOURCES: [&str; 2] = ["derived", "candles"];
pub const GROUPS: [&str; 7] = [
    "dte",
    "weekday",
    "month",
    "hour",
    "exit_reason",
    "leg",
    "vix_band",
];
pub const TRIAL_INDEX: &str = "trial_index";
pub const BASE: &str = "base";

pub const RUN_ID: &str =
    "The run's id, a UUID: from list_runs, list_shared_runs or get_sweep_trials.";
pub const SWEEP_ID: &str = "The sweep's id, a UUID, from list_sweeps.";
pub const STRATEGY_ID: &str = "The strategy's id, a UUID, from list_strategies.";
pub const ANALYSIS_ID: &str = "The analysis's id, a UUID, from list_analyses or get_run.";
pub const VIEW: &str = "The view to read: base, or an adjustment's id from \
                        list_run_adjustments. Left out, the run's current view.";
pub const CURSOR: &str = "The next_cursor of the page before, with the same other arguments.";
pub const DATE_FROM: &str = "The first day, YYYY-MM-DD, IST.";
pub const DATE_TO: &str = "The last day, YYYY-MM-DD, IST.";
pub const DTE: &str = "Only these days to expiry, as the run counts them: whole numbers, \
                       comma-separated, such as 0,1.";
pub const ON_WEEKDAYS: &str = "Only these weekdays, comma-separated: mon, tue, wed, thu, fri, \
                               sat, sun.";
pub const MONTH: &str = "Only trades entered in this month, YYYY-MM.";
pub const SIDE: &str = "Only legs of this side.";
pub const LEG: &str = "Only this leg, by its number as leg gives it in get_run_trades.";
pub const EXIT_REASON: &str = "Only trades closed for this reason.";
pub const RESULT: &str = "Only trades with a net profit (win) or a net loss (loss).";
pub const NAME_PART: &str = "Only names holding this text, in any case.";

pub fn instrument_kinds() -> Vec<&'static str> {
    Kind::ALL.into_iter().map(Kind::prefix).collect()
}

pub fn exit_reasons() -> Vec<&'static str> {
    FillReason::ALL.into_iter().map(FillReason::name).collect()
}

pub fn metrics() -> Vec<&'static str> {
    OBJECTIVES.into_iter().map(|(name, _)| name).collect()
}

pub fn trial_sorts() -> Vec<&'static str> {
    std::iter::once(TRIAL_INDEX).chain(metrics()).collect()
}

fn unknown(name: &str, allowed: &[&str]) -> ToolError {
    ToolError::BadArguments(format!("{name} is one of {}", allowed.join(", ")))
}

pub fn one_of(name: &str, given: Option<&str>, allowed: &[&str]) -> Result<(), ToolError> {
    match given {
        Some(word) if !allowed.contains(&word) => Err(unknown(name, allowed)),
        _ => Ok(()),
    }
}

pub fn each_of(name: &str, given: Option<&str>, allowed: &[&str]) -> Result<(), ToolError> {
    let mut words = given.into_iter().flat_map(|text| text.split(','));
    match words.all(|word| allowed.contains(&word.trim())) {
        true => Ok(()),
        false => Err(unknown(&format!("each {name}"), allowed)),
    }
}

pub fn view_named(name: &str, view: &str) -> Result<(), ToolError> {
    if view == BASE || view.parse::<uuid::Uuid>().is_ok() {
        return Ok(());
    }
    Err(ToolError::BadArguments(format!(
        "{name} is base or an adjustment's id, a UUID from list_run_adjustments"
    )))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/words.rs"]
mod tests;

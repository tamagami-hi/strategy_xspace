use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::results::{Opened, table};
use crate::jobs::charged::run_kind;
use serde_json::{Value, json};
use ssp_core::backtest::input::LeftOut;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::costs::brokerage::Plan;
use ssp_core::costs::freeze::Freezes;
use ssp_core::metrics::unknowns::{PlanSeen, Sources, unknowns};
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::read_json;
use ssp_core::results::trades::TRADES_FILE;
use ssp_core::results::view::{ViewDay, ViewTrade};
use ssp_core::tables::{BrokeragePlanRow, InstrumentKind};
use std::collections::BTreeMap;
use time::Date;

struct Seen {
    name: String,
    rows: Vec<BrokeragePlanRow>,
    kind: InstrumentKind,
}

pub(crate) fn fills_of(opened: &Opened) -> Result<Vec<Fill>, ApiError> {
    table(&opened.folder.join(FILLS_FILE))
}

pub(crate) fn marked(mut row: Value, parts: Vec<&'static str>) -> Value {
    row["unknown"] = json!(parts);
    row
}

pub(crate) fn left_out_of(opened: &Opened) -> Result<BTreeMap<Date, LeftOut>, ApiError> {
    let path = opened.folder.join(RUN_FILE);
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let record: RunRecord = read_json(&path).map_err(ApiError::internal)?;
    let named = record.left_out.into_iter().map(|out| (out.date, out));
    Ok(named.collect())
}

pub(crate) fn with_left_out(mut row: Value, out: Option<&LeftOut>) -> Value {
    row["left_out"] = out.map_or(
        Value::Null,
        |out| json!({ "status": out.status, "detail": out.detail }),
    );
    row
}

fn events_of(
    opened: &Opened,
    days: &[ViewDay],
    trades: &[ViewTrade],
) -> Result<Vec<Event>, ApiError> {
    let path = opened.folder.join(EVENTS_FILE);
    let unpriced = days
        .iter()
        .any(|viewed| viewed.kept && !viewed.day.status.is_gap() && viewed.day.gross_pnl.is_none());
    let unexited = trades
        .iter()
        .any(|viewed| viewed.trade.exit_price.is_none());
    match (unpriced || unexited) && path.exists() {
        true => table(&path),
        false => Ok(Vec::new()),
    }
}

async fn plan_of(state: &AppState, opened: &Opened) -> Result<Option<Seen>, ApiError> {
    let path = opened.folder.join(RUN_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let record: RunRecord = read_json(&path).map_err(ApiError::internal)?;
    let (Some(name), Ok(kind)) = (record.brokerage_plan, run_kind(&record.document)) else {
        return Ok(None);
    };
    let rows = tables::plan_rows(state.pool()?, &name)
        .await
        .map_err(ApiError::internal)?;
    Ok(Some(Seen { name, rows, kind }))
}

pub(crate) async fn unknowns_of(
    state: &AppState,
    opened: &Opened,
    metrics: &Value,
) -> Result<Value, ApiError> {
    let days: Vec<ViewDay> = table(&opened.view_file(DAILY_FILE))?;
    let trades: Vec<ViewTrade> = table(&opened.view_file(TRADES_FILE))?;
    let fills = fills_of(opened)?;
    let events = events_of(opened, &days, &trades)?;
    let seen = plan_of(state, opened).await?;
    let plan = seen.as_ref().map(|seen| PlanSeen {
        plan: Plan {
            name: &seen.name,
            rows: &seen.rows,
            freezes: Freezes::NONE,
        },
        run_kind: seen.kind,
    });
    let sources = Sources {
        days: &days,
        trades: &trades,
        fills: &fills,
        events: &events,
    };
    serde_json::to_value(unknowns(&sources, plan, metrics)).map_err(ApiError::internal)
}

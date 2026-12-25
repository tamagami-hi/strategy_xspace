use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::results::{Opened, table};
use crate::http::run_files::RunFiles;
use crate::jobs::charged::run_kind;
use serde_json::{Value, json};
use ssp_core::backtest::input::LeftOut;
use ssp_core::backtest::record::RunRecord;
use ssp_core::costs::brokerage::Plan;
use ssp_core::costs::freeze::Freezes;
use ssp_core::metrics::unknowns::{PlanSeen, Sources, unknowns};
use ssp_core::results::events::Event;
use ssp_core::results::fills::{FILLS_FILE, Fill};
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

pub(crate) fn left_out_of(record: Option<&RunRecord>) -> BTreeMap<Date, LeftOut> {
    record
        .map(|record| {
            let named = record.left_out.iter().map(|out| (out.date, out.clone()));
            named.collect()
        })
        .unwrap_or_default()
}

pub(crate) fn with_left_out(mut row: Value, out: Option<&LeftOut>) -> Value {
    row["left_out"] = out.map_or(
        Value::Null,
        |out| json!({ "status": out.status, "detail": out.detail }),
    );
    row
}

fn events_of<'f>(
    files: &'f RunFiles<'_>,
    days: &[ViewDay],
    trades: &[ViewTrade],
) -> Result<&'f [Event], ApiError> {
    let unpriced = days
        .iter()
        .any(|viewed| viewed.kept && !viewed.day.status.is_gap() && viewed.day.gross_pnl.is_none());
    let unexited = trades
        .iter()
        .any(|viewed| viewed.trade.exit_price.is_none());
    match unpriced || unexited {
        true => Ok(files.events()?.unwrap_or_default()),
        false => Ok(&[]),
    }
}

async fn plan_of(state: &AppState, files: &RunFiles<'_>) -> Result<Option<Seen>, ApiError> {
    let Some(record) = files.record()? else {
        return Ok(None);
    };
    let (Some(name), Ok(kind)) = (record.brokerage_plan.clone(), run_kind(&record.document)) else {
        return Ok(None);
    };
    let rows = tables::plan_rows(state.pool()?, &name)
        .await
        .map_err(ApiError::internal)?;
    Ok(Some(Seen { name, rows, kind }))
}

pub(crate) async fn unknowns_of(
    state: &AppState,
    files: &RunFiles<'_>,
    metrics: &Value,
) -> Result<Value, ApiError> {
    let days = files.view_days()?;
    let trades = files.view_trades()?;
    let fills = files.fills()?;
    let events = events_of(files, days, trades)?;
    let seen = plan_of(state, files).await?;
    let plan = seen.as_ref().map(|seen| PlanSeen {
        plan: Plan {
            name: &seen.name,
            rows: &seen.rows,
            freezes: Freezes::NONE,
        },
        run_kind: seen.kind,
    });
    let counted_on = files.counted_on()?;
    let sources = Sources {
        days,
        trades,
        fills,
        events,
        counted_on: &counted_on,
    };
    serde_json::to_value(unknowns(&sources, plan, metrics)).map_err(ApiError::internal)
}

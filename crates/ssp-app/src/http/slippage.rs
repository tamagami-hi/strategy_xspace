use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::filters::ViewQuery;
use crate::http::results::{opened, table, unless_trial_lacks};
use crate::http::run_files::RunFiles;
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use ssp_core::adjust::slippage::Percentage;
use ssp_core::backtest::left_out::counted_events;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::exposure::stored::NO_KIND;
use ssp_core::metrics::slippage::{SlippageInput, slippage_analysis};
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::floors::SaleFloors;
use ssp_core::results::json::read_json;
use ssp_core::results::trades::TRADES_FILE;
use ssp_core::results::view::{VIEW_FILE, ViewDay, ViewRecord, ViewTrade};
use std::collections::BTreeSet;
use time::Date;
use uuid::Uuid;

const NO_EVENT_LOG: &str = "a sweep's trial keeps no event log, so how many orders met a crossed \
                            touch (ask under bid) is unknown";

pub async fn slippage(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<ViewQuery>,
) -> Result<Json<Value>, ApiError> {
    let opened = opened(&state, &signed, id, query.adjustment.as_deref()).await?;
    let record: ViewRecord = read_json(&opened.view_file(VIEW_FILE)).map_err(ApiError::internal)?;
    let days: Vec<ViewDay> = table(&opened.view_file(DAILY_FILE))?;
    let trades: Vec<ViewTrade> = table(&opened.view_file(TRADES_FILE))?;
    let files = RunFiles::new(&opened);
    let left_out = files.left_out().map_err(ApiError::internal)?;
    let events = unless_trial_lacks::<Event>(&opened, EVENTS_FILE)?;
    let is_logged = events.is_some();
    let events = counted_events(events.unwrap_or_default(), left_out);
    let floors = SaleFloors::read(&opened.folder).map_err(ApiError::internal)?;
    let run: RunRecord = read_json(&opened.folder.join(RUN_FILE)).map_err(ApiError::internal)?;
    let kind = run
        .underlying_kind()
        .ok_or_else(|| ApiError::internal(NO_KIND))?;
    let kept: BTreeSet<Date> = days
        .iter()
        .filter(|viewed| viewed.kept)
        .map(|viewed| viewed.day.date)
        .collect();
    let kept = files.counted_on()?.dates_of(&kept);
    let settings = &record.settings;
    let percentage = settings.slippage_pct_ppb.map(|ppb| Percentage {
        ppb,
        scope: settings.slippage_scope,
    });
    let analysis = slippage_analysis(&SlippageInput {
        kind,
        fills: files.fills()?,
        trades: &trades,
        kept: &kept,
        percentage,
        floors: &floors,
        events: &events,
    });
    let mut shown = json!(analysis);
    if !is_logged {
        shown["crossed_touches"] = Value::Null;
        shown["labels"] = json!([analysis.labels, vec![NO_EVENT_LOG.to_string()]].concat());
    }
    Ok(Json(json!({ "view": opened.name(), "slippage": shown })))
}

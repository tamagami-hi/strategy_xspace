use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::filters::ViewQuery;
use crate::http::results::{opened, table};
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use ssp_core::adjust::slippage::Percentage;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::exposure::stored::NO_KIND;
use ssp_core::metrics::slippage::{SlippageInput, slippage_analysis};
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::floors::SaleFloors;
use ssp_core::results::json::read_json;
use ssp_core::results::trades::TRADES_FILE;
use ssp_core::results::view::{VIEW_FILE, ViewDay, ViewRecord, ViewTrade};
use std::collections::BTreeSet;
use time::Date;
use uuid::Uuid;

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
    let fills: Vec<Fill> = table(&opened.folder.join(FILLS_FILE))?;
    let events: Vec<Event> = table(&opened.folder.join(EVENTS_FILE))?;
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
    let settings = &record.settings;
    let percentage = settings.slippage_pct_ppb.map(|ppb| Percentage {
        ppb,
        scope: settings.slippage_scope,
    });
    let analysis = slippage_analysis(&SlippageInput {
        kind,
        fills: &fills,
        trades: &trades,
        kept: &kept,
        percentage,
        floors: &floors,
        events: &events,
    });
    Ok(Json(json!({ "view": opened.name(), "slippage": analysis })))
}

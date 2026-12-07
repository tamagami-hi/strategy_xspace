use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::candles::calendar::{Calendar, CandleDate, index_days, stock_days};
use ssp_core::candles::names::{Skip, Timeframe};
use ssp_core::catalogue::build::Query;
use std::path::PathBuf;

pub(crate) const INDEX: &str = "index";
pub(crate) const STOCK: &str = "stock";
const NO_CANDLE_DATA: &str = "no candle data";
pub(crate) const CATALOGUE_UNBUILT: &str =
    "the catalogue is not built: SSP_ARCHIVE_DIR is unset or unread";
const SOURCES: &str = "index:<NAME> or stock:<SYMBOL>";
const SKIPS: [Skip; 3] = [Skip::Partial, Skip::Misnamed, Skip::WrongYear];

#[derive(Debug, Deserialize)]
pub struct CandleDaysQuery {
    pub source: Option<String>,
}

pub(crate) fn candle_root(state: &AppState) -> Result<PathBuf, ApiError> {
    state
        .candles_dir
        .clone()
        .ok_or_else(|| ApiError::unconfigured(NO_CANDLE_DATA))
}

pub(crate) fn listed_kinds(state: &AppState, name: &str) -> Result<Vec<&'static str>, ApiError> {
    let catalogue = state.catalogues.answer(&Query::default());
    let catalogue = catalogue.ok_or_else(|| ApiError::unconfigured(CATALOGUE_UNBUILT))?;
    let listed = catalogue
        .underlyings
        .iter()
        .filter(|entry| entry.name == name);
    Ok(listed.map(|entry| entry.kind).collect())
}

pub(crate) fn hidden_message(kind: &str, name: &str) -> String {
    format!(
        "the catalogue lists no {kind} {name}; a name only the candle files hold is hidden (Q-96)"
    )
}

fn source_of(asked: Option<&str>) -> Result<(&'static str, &str), ApiError> {
    let refused =
        || ApiError::validation("the request is refused", vec![detail("source", SOURCES)]);
    let asked = asked.ok_or_else(refused)?;
    let (kind, name) = match asked.split_once(':') {
        Some(("index", name)) => (INDEX, name),
        Some(("stock", name)) => (STOCK, name),
        _ => return Err(refused()),
    };
    if name.is_empty() {
        return Err(refused());
    }
    Ok((kind, name))
}

fn day_view(kind: &str, day: &CandleDate) -> Value {
    if kind == STOCK {
        return json!({ "date": day.date.to_string() });
    }
    json!({
        "date": day.date.to_string(),
        "spot": day.spot,
        "chain": day.chain,
        "vix": day.vix,
    })
}

fn answer(source: &str, kind: &str, calendar: &Calendar, reason: Option<Value>) -> Value {
    let skipped: serde_json::Map<String, Value> = SKIPS
        .iter()
        .map(|skip| {
            let count = calendar.skipped.get(skip).copied().unwrap_or_default();
            (skip.name().to_string(), json!(count))
        })
        .collect();
    let days: Vec<Value> = calendar
        .days
        .iter()
        .map(|day| day_view(kind, day))
        .collect();
    let unreadable: Vec<String> = calendar
        .unreadable
        .iter()
        .map(|folder| folder.display().to_string())
        .collect();
    json!({
        "source": source,
        "timeframe": Timeframe::MINUTE.folder(),
        "step_seconds": Timeframe::MINUTE.step_seconds(),
        "days": days,
        "skipped": skipped,
        "unreadable": unreadable,
        "reason": reason,
    })
}

fn reason(code: &str, message: String) -> Option<Value> {
    Some(json!({ "code": code, "message": message }))
}

pub async fn days(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<CandleDaysQuery>,
) -> Result<Json<Value>, ApiError> {
    let source = asked.source.as_deref();
    let (kind, name) = source_of(source)?;
    let root = candle_root(&state)?;
    let source = source.unwrap_or_default();
    if !listed_kinds(&state, name)?.contains(&kind) {
        let hidden = reason("not_in_catalogue", hidden_message(kind, name));
        return Ok(Json(answer(source, kind, &Calendar::default(), hidden)));
    }
    let named = name.to_string();
    let read = tokio::task::spawn_blocking(move || match kind {
        INDEX => index_days(&root, &named),
        _ => stock_days(&root, &named),
    });
    let read = read.await.map_err(ApiError::internal)?;
    Ok(Json(match read {
        Ok(calendar) => answer(source, kind, &calendar, None),
        Err(unclassified) => {
            let why = reason("unclassified", unclassified.to_string());
            answer(source, kind, &Calendar::default(), why)
        }
    }))
}

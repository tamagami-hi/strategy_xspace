use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use crate::http::minutes::{archive_of, second_dates};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::candles::calendar::{Calendar, CandleDate, holds_chain, index_days, stock_days};
use ssp_core::candles::names::{Skip, Timeframe};
use ssp_core::catalogue::build::Query;
use std::collections::BTreeSet;
use std::path::PathBuf;
use time::Date;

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
    let mut kinds: Vec<&'static str> = listed.map(|entry| entry.kind).collect();
    let chain = state
        .candles_dir
        .as_deref()
        .is_some_and(|root| holds_chain(root, name));
    if chain && !kinds.contains(&INDEX) {
        kinds.push(INDEX);
    }
    Ok(kinds)
}

pub(crate) fn hidden_message(kind: &str, name: &str) -> String {
    match kind {
        INDEX => format!(
            "the catalogue lists no index {name}, and the candle files hold no option chain of it, so it is no underlying (SRC-13)"
        ),
        _ => format!(
            "the catalogue lists no stock {name}; the candle files name no stock by folder, so a stock only they hold is not offered (SRC-13)"
        ),
    }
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

fn day_view(kind: &str, day: &CandleDate, seconds: &BTreeSet<Date>) -> Value {
    if kind == STOCK {
        return json!({ "date": day.date.to_string() });
    }
    json!({
        "date": day.date.to_string(),
        "spot": day.spot,
        "chain": day.chain,
        "vix": day.vix,
        "seconds": seconds.contains(&day.date),
    })
}

struct Listed<'a> {
    source: &'a str,
    kind: &'a str,
    calendar: &'a Calendar,
    seconds: &'a BTreeSet<Date>,
}

fn answer(listed: &Listed<'_>, reason: Option<Value>) -> Value {
    let Listed {
        source,
        kind,
        calendar,
        seconds,
    } = *listed;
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
        .map(|day| day_view(kind, day, seconds))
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
    let empty = (Calendar::default(), BTreeSet::new());
    let listed = |(calendar, seconds): &(Calendar, BTreeSet<Date>), why| {
        let listed = Listed {
            source,
            kind,
            calendar,
            seconds,
        };
        Json(answer(&listed, why))
    };
    if !listed_kinds(&state, name)?.contains(&kind) {
        let hidden = reason("not_in_catalogue", hidden_message(kind, name));
        return Ok(listed(&empty, hidden));
    }
    let named = name.to_string();
    let archive = archive_of(&state);
    let read = tokio::task::spawn_blocking(move || match kind {
        INDEX => index_days(&root, &named)
            .map(|calendar| (calendar, second_dates(archive.as_deref(), &named))),
        _ => stock_days(&root, &named).map(|calendar| (calendar, BTreeSet::new())),
    });
    let read = read.await.map_err(ApiError::internal)?;
    Ok(match read {
        Ok(read) => listed(&read, None),
        Err(unclassified) => listed(&empty, reason("unclassified", unclassified.to_string())),
    })
}

use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::coarse_days::{CoarseDays, coarse_days, timeframe_asked, with_coarse};
use crate::http::error::ApiError;
use crate::http::extract::Params;
use crate::http::minutes::{archive_of, second_dates};
use crate::http::runs_from::{Judge, with_runs_from};
use crate::http::stock_days::stock_answer;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::candles::calendar::{Calendar, CandleDate, chain_dates, holds_chain, index_days};
use ssp_core::candles::names::{Skip, Timeframe};
use ssp_core::catalogue::build::Query;
use ssp_core::exchange::UnderlyingKind;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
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
    pub timeframe: Option<String>,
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
    if state.stock_lists.read().knows(name) && !kinds.contains(&STOCK) {
        kinds.push(STOCK);
    }
    Ok(kinds)
}

pub(crate) fn hidden_message(kind: &str, name: &str) -> String {
    match kind {
        INDEX => format!(
            "the catalogue lists no index {name}, and the candle files hold no option chain of it, so it is no underlying (SRC-13)"
        ),
        _ => format!(
            "the catalogue lists no stock {name}, and no EQUITY day read lists it, so it is no underlying (SRC-13)"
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

pub(crate) fn with_expiry(mut view: Value, expiry: Option<&Date>) -> Value {
    if let Some(expiry) = expiry {
        view["expiry"] = json!(expiry.to_string());
    }
    view
}

fn day_view(day: &CandleDate, seconds: &BTreeSet<Date>, expiries: &BTreeMap<Date, Date>) -> Value {
    let view = json!({
        "date": day.date.to_string(),
        "spot": day.spot,
        "chain": day.chain,
        "vix": day.vix,
        "futures": day.futures,
        "seconds": seconds.contains(&day.date),
    });
    with_expiry(view, expiries.get(&day.date))
}

pub(crate) fn answer(
    source: &str,
    calendar: &Calendar,
    days: Vec<Value>,
    reason: Option<Value>,
) -> Value {
    let skipped: serde_json::Map<String, Value> = SKIPS
        .iter()
        .map(|skip| {
            let count = calendar.skipped.get(skip).copied().unwrap_or_default();
            (skip.name().to_string(), json!(count))
        })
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

pub(crate) fn reason(code: &str, message: String) -> Option<Value> {
    Some(json!({ "code": code, "message": message }))
}

pub async fn days(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<CandleDaysQuery>,
) -> Result<Json<Value>, ApiError> {
    let source = asked.source.as_deref();
    let (kind, name) = source_of(source)?;
    let timeframe = timeframe_asked(asked.timeframe.as_deref())?;
    let root = candle_root(&state)?;
    let source = source.unwrap_or_default();
    if kind == STOCK {
        let Json(answered) = stock_answer(&state, root, source, name).await?;
        return Ok(Json(with_coarse(
            answered,
            timeframe.map(|_| CoarseDays::new()).as_ref(),
        )));
    }
    let empty = Calendar::default();
    if !listed_kinds(&state, name)?.contains(&kind) {
        let hidden = reason("not_in_catalogue", hidden_message(kind, name));
        return Ok(Json(answer(source, &empty, Vec::new(), hidden)));
    }
    let named = name.to_string();
    let archive = archive_of(&state);
    let kept = Arc::clone(&state.chain_expiries);
    let catalogues = Arc::clone(&state.catalogues);
    let read = tokio::task::spawn_blocking(move || {
        index_days(&root, &named).map(|calendar| {
            let dates = chain_dates(&calendar.days);
            let expiries = kept.of(&root, UnderlyingKind::Index, &named, &dates);
            let seconds = second_dates(archive.as_deref(), &named);
            let coarse = timeframe.map(|asked| coarse_days(&root, &named, asked));
            let judge = Judge {
                catalogues: &catalogues,
                root: &root,
                kept: &kept,
            };
            let runs_from = judge.index(&named, (&dates, coarse.as_ref()), &expiries);
            (calendar, seconds, expiries, coarse, runs_from)
        })
    });
    let read = read.await.map_err(ApiError::internal)?;
    Ok(Json(match read {
        Ok((calendar, seconds, expiries, coarse, runs_from)) => {
            let days = calendar
                .days
                .iter()
                .map(|day| day_view(day, &seconds, &expiries))
                .collect();
            let answered = with_coarse(answer(source, &calendar, days, None), coarse.as_ref());
            with_runs_from(answered, runs_from)
        }
        Err(unclassified) => answer(
            source,
            &empty,
            Vec::new(),
            reason("unclassified", unclassified.to_string()),
        ),
    }))
}

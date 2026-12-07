use crate::admin::lot_coverage::{CoveredDay, covered_days};
use crate::admin::lots::valid_underlying;
use crate::auth::login::unix_ms;
use crate::auth::session::Admin;
use crate::db::key_page::KeyPage;
use crate::db::lot_lists::{self, After, DayFilter, DayLot, Download, NO_EXPIRY};
use crate::db::page::{Page, PageQuery, PageRequest};
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::jobs::lot_days::held_underlyings;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use ssp_core::archive::layout::parse_date;
use ssp_core::tables::InstrumentKind;

const COVERAGE: &str = "lot_days";
const DAY: &str = "lot_day";

#[derive(Debug, Default, Deserialize)]
pub struct DayQuery {
    pub underlying: Option<String>,
    pub disagreeing: Option<bool>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

fn after_of(key: &str) -> Option<After> {
    let mut parts = key.rsplitn(3, '|');
    let (expiry, kind, underlying) = (parts.next()?, parts.next()?, parts.next()?);
    let expiry = match expiry {
        NO_EXPIRY => None,
        text => Some(parse_date(text)?),
    };
    let kind = InstrumentKind::from_name(kind)?;
    valid_underlying(underlying).then(|| After {
        underlying: underlying.to_string(),
        kind,
        expiry,
    })
}

fn lot_view(row: DayLot) -> Value {
    let (lot_size, source) = match (row.dhan, row.nse) {
        (Some(lot), _) => (Some(lot), Some("dhan")),
        (None, Some(lot)) => (Some(lot), Some("nse")),
        (None, None) => (None, None),
    };
    let disagrees = matches!((row.nse, row.dhan), (Some(nse), Some(dhan)) if nse != dhan);
    json!({
        "underlying": row.underlying,
        "instrument_kind": row.instrument_kind,
        "expiry_date": row.expiry.map(|expiry| expiry.to_string()),
        "lot_size": lot_size,
        "source": source,
        "nse_lot": row.nse,
        "nse_date": row.nse_day.map(|day| day.to_string()),
        "dhan_lot": row.dhan,
        "disagrees": disagrees,
    })
}

fn page_error(error: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(error.to_string())
}

pub async fn day(
    State(state): State<AppState>,
    _: Admin,
    Ids(date): Ids<String>,
    Params(query): Params<DayQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let day = parse_date(&date).ok_or_else(|| ApiError::bad_request("the date is not a date"))?;
    let underlying = query.underlying.as_deref();
    if underlying.is_some_and(|name| !valid_underlying(name)) {
        return Err(ApiError::bad_request("the underlying is not a name"));
    }
    let page = PageQuery {
        limit: query.limit,
        cursor: query.cursor,
    };
    let page = KeyPage::parse(&page, DAY, |key| after_of(key).is_some()).map_err(page_error)?;
    let after = page.after.as_deref().and_then(after_of);
    let held = held_underlyings(&state.catalogues).map(|held| held.into_iter().collect());
    let filter = DayFilter {
        day,
        underlying,
        disagreeing: query.disagreeing.unwrap_or(false),
        held,
    };
    let lots = lot_lists::day_lots(state.pool()?, filter, after.as_ref(), &page).await?;
    Ok(Json(lots.map(lot_view)))
}

pub async fn coverage(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<PageQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let page =
        KeyPage::parse(&query, COVERAGE, |key| parse_date(key).is_some()).map_err(page_error)?;
    let pool = state.pool()?;
    let files = lot_lists::files(pool).await?;
    let held: Option<Vec<String>> =
        held_underlyings(&state.catalogues).map(|held| held.into_iter().collect());
    let disagreeing = lot_lists::disagreeing_days(pool, held.as_deref()).await?;
    let holidays = tables::holidays(pool).await.map_err(ApiError::internal)?;
    let today = state.clock.now().to_offset(IST).date();
    let after = page.after.as_deref().and_then(parse_date);
    let days: Vec<CoveredDay> = covered_days(&files, &disagreeing, &holidays, today)
        .into_iter()
        .rev()
        .filter(|day| after.is_none_or(|after| day.date < after))
        .collect();
    let total = i64::try_from(days.len()).unwrap_or(i64::MAX);
    let fetched = usize::try_from(page.fetch_limit()).unwrap_or(usize::MAX);
    let days: Vec<CoveredDay> = days.into_iter().take(fetched).collect();
    let listed = page.finish(days, total, |day| day.date.to_string());
    Ok(Json(listed.map(|day| day.view())))
}

fn download_view(row: Download) -> Value {
    json!({
        "job_id": row.id,
        "date": row.target.0["after_close"],
        "status": row.status,
        "created_ts": unix_ms(row.created_at),
        "started_ts": row.started_at.map(unix_ms),
        "finished_ts": row.finished_at.map(unix_ms),
        "error": row.error,
        "summary": row.progress.map(|summary| summary.0),
    })
}

pub async fn downloads(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<PageQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let request = PageRequest::parse(&query).map_err(page_error)?;
    let listed = lot_lists::downloads(state.pool()?, &request).await?;
    Ok(Json(listed.map(download_view)))
}

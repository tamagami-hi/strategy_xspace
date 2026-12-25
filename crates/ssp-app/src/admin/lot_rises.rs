use crate::admin::costs::record;
use crate::admin::rates::{date_of, refused, text_of};
use crate::auth::session::Admin;
use crate::db::lot_rises::{self, RiseKey};
use crate::db::stock_splits::{self, EnteredSplit};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Body;
use crate::jobs::lot_rises::LotRise;
use crate::jobs::split_proposals::SAME_ACTION_DAYS;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use time::Date;

const KIND: &str = "lot_rise";

#[derive(Debug, Deserialize)]
pub struct RiseFields {
    pub symbol: String,
    pub day: String,
}

fn explained_by<'a>(split: &EnteredSplit, rises: &'a [LotRise]) -> Option<&'a LotRise> {
    let apart = |rise: &LotRise| (split.first_day - rise.day).whole_days().abs();
    let own = || rises.iter().filter(|rise| rise.symbol == split.symbol);
    let proposed_from = own().find(|rise| split.lots_day == Some(rise.day));
    proposed_from.or_else(|| {
        own()
            .filter(|rise| split.event.is_none() || !rise.is_split_or_bonus)
            .filter(|rise| apart(rise) <= i64::from(SAME_ACTION_DAYS))
            .min_by_key(|rise| (apart(rise), rise.day))
    })
}

pub fn unexplained(
    rises: &[LotRise],
    entered: &[EnteredSplit],
    put_away: &[RiseKey],
) -> Vec<LotRise> {
    let in_table = entered.iter().filter(|split| !split.is_removed);
    let explained: Vec<&LotRise> = in_table
        .filter_map(|split| explained_by(split, rises))
        .collect();
    let is_refused = |rise: &LotRise| {
        let mut removed = entered.iter().filter(|split| split.is_removed);
        let is_own =
            |split: &EnteredSplit| split.symbol == rise.symbol && split.lots_day == Some(rise.day);
        rise.is_split_or_bonus && removed.any(is_own)
    };
    let is_put_away = |rise: &LotRise| {
        let mut keys = put_away.iter();
        keys.any(|(symbol, day)| *symbol == rise.symbol && *day == rise.day)
    };
    rises
        .iter()
        .filter(|rise| !explained.contains(rise) && !is_refused(rise) && !is_put_away(rise))
        .cloned()
        .collect()
}

pub async fn open_rises(
    state: &AppState,
    entered: &[EnteredSplit],
) -> Result<Option<Vec<LotRise>>, ApiError> {
    let Some(rises) = state.lot_rises.read() else {
        return Ok(None);
    };
    let put_away = lot_rises::put_away(state.pool()?).await?;
    Ok(Some(unexplained(&rises, entered, &put_away)))
}

fn view(rise: &LotRise) -> Value {
    json!({
        "symbol": rise.symbol,
        "day": rise.day.to_string(),
        "first_day": rise.first_day.map(|day| day.to_string()),
        "earliest": rise.earliest.map(|day| day.to_string()),
        "was": rise.was,
        "lot": rise.lot,
    })
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let entered = stock_splits::entered(state.pool()?).await?;
    let open = open_rises(&state, &entered).await?;
    let items: Vec<Value> = open.iter().flatten().map(view).collect();
    Ok(Json(json!({ "looked": open.is_some(), "items": items })))
}

fn gone(symbol: &str, day: Date) -> ApiError {
    ApiError::conflict(format!(
        "no rise of {symbol} in NSE's file of {day} waits to be explained: read the list again"
    ))
}

pub async fn put_away(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<RiseFields>,
) -> Result<StatusCode, ApiError> {
    let mut problems = Vec::new();
    let symbol = text_of("symbol", &fields.symbol, &mut problems);
    let day = date_of("day", &fields.day, &mut problems);
    let Some(day) = day.filter(|_| problems.is_empty()) else {
        return Err(refused(problems));
    };
    let pool = state.pool()?;
    let entered = stock_splits::entered(pool).await?;
    let open = open_rises(&state, &entered).await?.unwrap_or_default();
    let is_asked = |rise: &&LotRise| rise.symbol == symbol && rise.day == day;
    let rise = open
        .iter()
        .find(is_asked)
        .ok_or_else(|| gone(symbol, day))?;
    let mut transaction = pool.begin().await?;
    let by = (admin.user.id, state.clock.now());
    let id = lot_rises::insert(&mut transaction, (symbol, day), by).await?;
    let id = id.ok_or_else(|| gone(symbol, day))?;
    let detail =
        json!({ "symbol": symbol, "day": day.to_string(), "was": rise.was, "lot": rise.lot });
    let action = "lot_rise_put_away";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        Some(detail),
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/admin/lot_rises.rs"]
mod tests;

use crate::admin::costs::{change as changed, conflict, rebuild_catalogue, record};
use crate::admin::rates::{date_of, refused, text_of};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::stock_splits::{self, NewSplit, SplitRow};
use crate::http::AppState;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use ssp_core::splits::SplitKind;

const KIND: &str = "stock_split";
const MOST_SHARES: i32 = 10_000;
const CONFIRMED: &str =
    "a confirmed split is not changed: remove it and enter it again if it is wrong";

#[derive(Debug, Deserialize)]
pub struct SplitFields {
    pub symbol: String,
    pub first_day: String,
    pub new_shares: i64,
    pub old_shares: i64,
    pub kind: String,
    pub source: String,
    pub note: Option<String>,
}

pub fn view(row: &SplitRow) -> Value {
    let by = |name: &Option<String>| name.as_ref().map(|name| json!({ "username": name }));
    json!({
        "id": row.id,
        "symbol": row.symbol,
        "first_day": row.first_day.to_string(),
        "new_shares": row.new_shares,
        "old_shares": row.old_shares,
        "kind": row.kind,
        "source": row.source,
        "note": row.note,
        "entered_by": by(&row.entered_by_username),
        "entered_ts": unix_ms(row.entered_at),
        "confirmed_by": by(&row.confirmed_by_username),
        "confirmed_ts": row.confirmed_at.map(unix_ms),
    })
}

fn shares_of(field: &str, shares: i64, problems: &mut Vec<Detail>) -> i32 {
    let known = i32::try_from(shares).ok();
    let known = known.filter(|shares| (1..=MOST_SHARES).contains(shares));
    known.unwrap_or_else(|| {
        let words = format!("a whole number from 1 to {MOST_SHARES}");
        problems.push(detail(field, &words));
        1
    })
}

fn divisor(one: i32, other: i32) -> i32 {
    match other {
        0 => one,
        _ => divisor(other, one % other),
    }
}

fn checked(fields: &SplitFields) -> Result<NewSplit<'_>, ApiError> {
    let mut problems = Vec::new();
    let symbol = text_of("symbol", &fields.symbol, &mut problems);
    let first_day = date_of("first_day", &fields.first_day, &mut problems);
    let new = shares_of("new_shares", fields.new_shares, &mut problems);
    let old = shares_of("old_shares", fields.old_shares, &mut problems);
    let kind = SplitKind::from_name(fields.kind.trim());
    if kind.is_none() {
        problems.push(detail("kind", "split or bonus"));
    }
    if problems.is_empty() && new == old {
        problems.push(detail(
            "new_shares",
            "not the same number as the old shares",
        ));
    }
    if problems.is_empty() && kind == Some(SplitKind::Bonus) && new < old {
        problems.push(detail(
            "new_shares",
            "more than the old shares, for a bonus",
        ));
    }
    let source = text_of("source", &fields.source, &mut problems);
    let common = divisor(new, old);
    match (first_day, kind) {
        (Some(first_day), Some(kind)) if problems.is_empty() => Ok(NewSplit {
            symbol,
            first_day,
            new_shares: new / common,
            old_shares: old / common,
            kind,
            source,
            note: fields.note.as_deref().map_or("", str::trim),
        }),
        _ => Err(refused(problems)),
    }
}

async fn known(connection: &mut PgConnection, split: &NewSplit<'_>) -> Result<(), ApiError> {
    if stock_splits::is_listed(connection, split.symbol).await? {
        return Ok(());
    }
    let words = format!("no lot of a stock named {} is known", split.symbol);
    Err(refused(vec![detail("symbol", &words)]))
}

async fn found(connection: &mut PgConnection, id: i64) -> Result<SplitRow, ApiError> {
    let row = stock_splits::one(connection, id).await?;
    row.ok_or_else(ApiError::not_found)
}

fn named(split: &NewSplit<'_>) -> String {
    format!("{} on {}", split.symbol, split.first_day)
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = stock_splits::list(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<SplitFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let split = checked(&fields)?;
    let mut transaction = state.pool()?.begin().await?;
    known(&mut transaction, &split).await?;
    let (by, now) = (Some(admin.user.id), state.clock.now());
    let id = stock_splits::insert(&mut transaction, &split, by, now)
        .await
        .map_err(|error| conflict(error, || named(&split)))?;
    let entered = view(&found(&mut transaction, id).await?);
    let (action, detail) = ("stock_split_entered", Some(entered.clone()));
    record(&mut transaction, &state, &admin, action, (KIND, id), detail).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok((StatusCode::CREATED, Json(entered)))
}

pub async fn change(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(fields): Body<SplitFields>,
) -> Result<Json<Value>, ApiError> {
    let split = checked(&fields)?;
    let mut transaction = state.pool()?.begin().await?;
    known(&mut transaction, &split).await?;
    let was = view(&found(&mut transaction, id).await?);
    let is_changed = stock_splits::change(&mut transaction, id, &split)
        .await
        .map_err(|error| conflict(error, || named(&split)))?;
    if !is_changed {
        return Err(ApiError::conflict(CONFIRMED));
    }
    let now = view(&found(&mut transaction, id).await?);
    let (action, detail) = ("stock_split_changed", changed(was, &now));
    record(&mut transaction, &state, &admin, action, (KIND, id), detail).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(Json(now))
}

pub async fn confirm(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<Json<Value>, ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    found(&mut transaction, id).await?;
    let now = state.clock.now();
    if !stock_splits::confirm(&mut transaction, id, admin.user.id, now).await? {
        return Err(ApiError::conflict("the split is confirmed already"));
    }
    let row = view(&found(&mut transaction, id).await?);
    let (action, detail) = ("stock_split_confirmed", Some(row.clone()));
    record(&mut transaction, &state, &admin, action, (KIND, id), detail).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(Json(row))
}

pub async fn remove(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    let row = view(&found(&mut transaction, id).await?);
    if !stock_splits::remove(&mut transaction, id, state.clock.now()).await? {
        return Err(ApiError::not_found());
    }
    let action = "stock_split_removed";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        Some(row),
    )
    .await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

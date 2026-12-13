use crate::admin::costs::{self, change, conflict, rebuild_catalogue, record, source_of};
use crate::admin::rates::{date_of, refused};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::cost_rows::{self, CostTable, LotRow, NewLot};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

pub const LOT_KINDS: [&str; 5] = [
    "index_option",
    "index_future",
    "stock_future",
    "stock_option",
    "equity",
];
pub const UNDERLYING_BYTES: usize = 64;
const KIND: &str = "lot_size";

#[derive(Debug, Deserialize)]
pub struct LotFields {
    pub underlying: String,
    pub instrument_kind: String,
    pub lot_size: i64,
    pub first_expiry: String,
    pub note: Option<String>,
}

pub fn view(row: &LotRow) -> Value {
    json!({
        "id": row.id,
        "underlying": row.underlying,
        "instrument_kind": row.instrument_kind,
        "lot_size": row.lot_size,
        "first_expiry": row.first_expiry.to_string(),
        "source": row.source,
        "verified": row.verified,
        "verified_ts": row.verified_at.map(unix_ms),
        "note": row.note,
    })
}

pub fn valid_underlying(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= UNDERLYING_BYTES
        && !name.contains(':')
        && !name.chars().any(char::is_whitespace)
}

fn checked<'a>(fields: &'a LotFields, source: &'a str) -> Result<NewLot<'a>, ApiError> {
    let mut problems = Vec::new();
    let underlying = fields.underlying.trim();
    if !valid_underlying(underlying) {
        problems.push(detail(
            "underlying",
            "1 to 64 characters, with no space or colon",
        ));
    }
    let kind = fields.instrument_kind.trim();
    if !LOT_KINDS.contains(&kind) {
        problems.push(detail(
            "instrument_kind",
            "index_option, index_future, stock_future, stock_option or equity",
        ));
    }
    let lot_size = i32::try_from(fields.lot_size).ok().filter(|lot| *lot >= 1);
    if lot_size.is_none() {
        problems.push(detail("lot_size", "a whole number from 1"));
    }
    let first_expiry = date_of("first_expiry", &fields.first_expiry, &mut problems);
    match (lot_size, first_expiry) {
        (Some(lot_size), Some(first_expiry)) if problems.is_empty() => Ok(NewLot {
            underlying,
            instrument_kind: kind,
            lot_size,
            first_expiry,
            source,
            note: fields.note.as_deref().map_or("", str::trim),
        }),
        _ => Err(refused(problems)),
    }
}

fn key(lot: &NewLot<'_>) -> String {
    format!(
        "{} {} from {}",
        lot.underlying, lot.instrument_kind, lot.first_expiry
    )
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = cost_rows::lots(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<LotFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let source = source_of(&admin);
    let lot = checked(&fields, &source)?;
    let mut transaction = state.pool()?.begin().await?;
    let id = cost_rows::insert_lot(&mut transaction, &lot)
        .await
        .map_err(|error| conflict(error, || key(&lot)))?;
    let row = cost_rows::lot(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let entered = view(&row);
    let target = (KIND, id);
    let action = "lot_size_entered";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        target,
        Some(entered.clone()),
    )
    .await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok((StatusCode::CREATED, Json(entered)))
}

pub async fn change_row(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(fields): Body<LotFields>,
) -> Result<Json<Value>, ApiError> {
    let source = source_of(&admin);
    let lot = checked(&fields, &source)?;
    let mut transaction = state.pool()?.begin().await?;
    let was = cost_rows::lot(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    cost_rows::change_lot(&mut transaction, id, &lot)
        .await
        .map_err(|error| conflict(error, || key(&lot)))?;
    let row = cost_rows::lot(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let now = view(&row);
    let changed = change(view(&was), &now);
    record(
        &mut transaction,
        &state,
        &admin,
        "lot_size_changed",
        (KIND, id),
        changed,
    )
    .await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(Json(now))
}

pub async fn verify(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<Json<Value>, ApiError> {
    costs::verify(&state, &admin, CostTable::LotSizes, KIND, id).await?;
    let mut connection = state.pool()?.acquire().await?;
    let row = cost_rows::lot(&mut connection, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(view(&row)))
}

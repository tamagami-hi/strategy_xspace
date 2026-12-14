use crate::admin::costs::{self, change, conflict, record, source_of};
use crate::admin::lots::valid_underlying;
use crate::admin::rates::{date_of, refused};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::cost_rows::CostTable;
use crate::db::freeze_rows::{self, FreezeQuantityRow, NewFreeze};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

pub const FREEZE_KINDS: [&str; 4] = [
    "index_option",
    "index_future",
    "stock_future",
    "stock_option",
];
const KIND: &str = "freeze_quantity";

#[derive(Debug, Deserialize)]
pub struct FreezeFields {
    pub underlying: String,
    pub instrument_kind: String,
    pub freeze_qty: i64,
    pub effective_from: String,
    pub note: Option<String>,
}

pub fn view(row: &FreezeQuantityRow) -> Value {
    json!({
        "id": row.id,
        "underlying": row.underlying,
        "instrument_kind": row.instrument_kind,
        "freeze_qty": row.freeze_qty,
        "effective_from": row.effective_from.to_string(),
        "source": row.source,
        "verified": row.verified,
        "verified_ts": row.verified_at.map(unix_ms),
        "note": row.note,
    })
}

fn checked<'a>(fields: &'a FreezeFields, source: &'a str) -> Result<NewFreeze<'a>, ApiError> {
    let mut problems = Vec::new();
    let underlying = fields.underlying.trim();
    if !valid_underlying(underlying) {
        problems.push(detail(
            "underlying",
            "1 to 64 characters, with no space or colon",
        ));
    }
    let kind = fields.instrument_kind.trim();
    if !FREEZE_KINDS.contains(&kind) {
        problems.push(detail(
            "instrument_kind",
            "index_option, index_future, stock_future or stock_option",
        ));
    }
    if fields.freeze_qty < 1 {
        problems.push(detail("freeze_qty", "a whole number of units from 1"));
    }
    let effective_from = date_of("effective_from", &fields.effective_from, &mut problems);
    match effective_from {
        Some(effective_from) if problems.is_empty() => Ok(NewFreeze {
            underlying,
            instrument_kind: kind,
            freeze_qty: fields.freeze_qty,
            effective_from,
            source,
            note: fields.note.as_deref().map_or("", str::trim),
        }),
        _ => Err(refused(problems)),
    }
}

fn key(freeze: &NewFreeze<'_>) -> String {
    format!(
        "{} {} from {}",
        freeze.underlying, freeze.instrument_kind, freeze.effective_from
    )
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = freeze_rows::freezes(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<FreezeFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let source = source_of(&admin);
    let freeze = checked(&fields, &source)?;
    let mut transaction = state.pool()?.begin().await?;
    let id = freeze_rows::insert_freeze(&mut transaction, &freeze)
        .await
        .map_err(|error| conflict(error, || key(&freeze)))?;
    let row = freeze_rows::freeze(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let entered = view(&row);
    let detail = Some(entered.clone());
    let action = "freeze_quantity_entered";
    record(&mut transaction, &state, &admin, action, (KIND, id), detail).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(entered)))
}

pub async fn change_row(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(fields): Body<FreezeFields>,
) -> Result<Json<Value>, ApiError> {
    let source = source_of(&admin);
    let freeze = checked(&fields, &source)?;
    let mut transaction = state.pool()?.begin().await?;
    let was = freeze_rows::freeze(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    freeze_rows::change_freeze(&mut transaction, id, &freeze)
        .await
        .map_err(|error| conflict(error, || key(&freeze)))?;
    let row = freeze_rows::freeze(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let now = view(&row);
    let changed = change(view(&was), &now);
    let action = "freeze_quantity_changed";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        changed,
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(now))
}

pub async fn verify(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<Json<Value>, ApiError> {
    costs::verify(&state, &admin, CostTable::FreezeQuantities, KIND, id).await?;
    let mut connection = state.pool()?.acquire().await?;
    let row = freeze_rows::freeze(&mut connection, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(view(&row)))
}

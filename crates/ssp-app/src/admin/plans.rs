use crate::admin::percent;
use crate::admin::rates::{date_of, ppb_of, refused, text_of};
use crate::auth::login::{actor_event, detail, unix_ms};
use crate::auth::session::{Admin, SignedIn};
use crate::db::admin_rows::{self, NewPlan, PlanRow, RowError};
use crate::db::audit;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::tables::InstrumentKind;

#[derive(Debug, Deserialize)]
pub struct PlanFields {
    pub name: String,
    pub instrument_kind: String,
    pub per_order_paise: Option<i64>,
    pub pct: Option<String>,
    pub cap_paise: Option<i64>,
    pub effective_from: String,
    pub note: Option<String>,
}

fn view(row: &PlanRow) -> Value {
    json!({
        "id": row.id,
        "name": row.name,
        "instrument_kind": row.instrument_kind,
        "per_order_paise": row.per_order_paise,
        "pct": row.pct_ppb.map(percent::text),
        "pct_ppb": row.pct_ppb,
        "cap_paise": row.cap_paise,
        "effective_from": row.effective_from.to_string(),
        "source": row.source,
        "verified": row.verified,
        "verified_ts": row.verified_at.map(unix_ms),
        "note": row.note,
    })
}

fn checked<'a>(fields: &'a PlanFields, source: &'a str) -> Result<NewPlan<'a>, ApiError> {
    let mut problems = Vec::new();
    let name = text_of("name", &fields.name, &mut problems);
    let kind = fields.instrument_kind.trim();
    if InstrumentKind::from_name(kind).is_none() {
        problems.push(detail("instrument_kind", "not an instrument kind"));
    }
    let pct_ppb = fields
        .pct
        .as_deref()
        .and_then(|pct| ppb_of("pct", pct, &mut problems));
    if fields.per_order_paise.is_none() && fields.pct.is_none() {
        problems.push(detail(
            "per_order_paise",
            "a plan charges per order, a percentage or both",
        ));
    }
    for (field, value) in [
        ("per_order_paise", fields.per_order_paise),
        ("cap_paise", fields.cap_paise),
    ] {
        if value.is_some_and(|value| value < 0) {
            problems.push(detail(field, "negative"));
        }
    }
    if pct_ppb == Some(0) && fields.per_order_paise.is_some() {
        problems.push(detail(
            "pct",
            "a percentage of 0 charges nothing beside a fee per order: leave it blank",
        ));
    }
    if fields.cap_paise == Some(0) {
        problems.push(detail(
            "cap_paise",
            "a cap of 0 charges nothing: leave it blank for no cap",
        ));
    }
    let effective_from = date_of("effective_from", &fields.effective_from, &mut problems);
    match effective_from {
        Some(effective_from) if problems.is_empty() => Ok(NewPlan {
            name,
            instrument_kind: kind,
            per_order_paise: fields.per_order_paise,
            pct_ppb,
            cap_paise: fields.cap_paise,
            effective_from,
            source,
            note: fields.note.as_deref().map_or("", str::trim),
        }),
        _ => Err(refused(problems)),
    }
}

async fn record(
    state: &AppState,
    admin: &SignedIn,
    action: &str,
    id: i64,
    detail: Value,
    connection: &mut sqlx::PgConnection,
) -> sqlx::Result<()> {
    let mut event = actor_event(&admin.user, action, &admin.access_email, &admin.client);
    event.target_kind = Some("brokerage_plan");
    event.target_id = Some(id.to_string());
    event.detail = Some(detail);
    audit::record(connection, &event, state.clock.now()).await
}

fn taken(plan: &NewPlan<'_>) -> ApiError {
    ApiError::conflict(format!(
        "{} already has a {} row from {}",
        plan.name, plan.instrument_kind, plan.effective_from
    ))
}

async fn items(state: &AppState) -> Result<Json<Value>, ApiError> {
    let rows = admin_rows::plans(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    items(&state).await
}

pub async fn choices(State(state): State<AppState>, _: SignedIn) -> Result<Json<Value>, ApiError> {
    items(&state).await
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<PlanFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let source = format!("entered by {}", admin.user.username);
    let plan = checked(&fields, &source)?;
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    let id = match admin_rows::insert_plan(&mut transaction, &plan).await {
        Ok(id) => id,
        Err(RowError::Taken) => return Err(taken(&plan)),
        Err(RowError::Database(error)) => return Err(error.into()),
    };
    let detail = json!({ "name": plan.name, "instrument_kind": plan.instrument_kind });
    record(
        &state,
        &admin,
        "brokerage_plan_entered",
        id,
        detail,
        &mut transaction,
    )
    .await?;
    transaction.commit().await?;
    let row = admin_rows::plan(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok((StatusCode::CREATED, Json(view(&row))))
}

pub async fn change(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(fields): Body<PlanFields>,
) -> Result<Json<Value>, ApiError> {
    let source = format!("entered by {}", admin.user.username);
    let plan = checked(&fields, &source)?;
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    match admin_rows::change_plan(&mut transaction, id, &plan).await {
        Ok(true) => {}
        Ok(false) => return Err(ApiError::not_found()),
        Err(RowError::Taken) => return Err(taken(&plan)),
        Err(RowError::Database(error)) => return Err(error.into()),
    }
    let detail = json!({ "name": plan.name, "instrument_kind": plan.instrument_kind });
    record(
        &state,
        &admin,
        "brokerage_plan_changed",
        id,
        detail,
        &mut transaction,
    )
    .await?;
    transaction.commit().await?;
    let row = admin_rows::plan(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(view(&row)))
}

pub async fn verify(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    if !admin_rows::verify_plan(&mut transaction, id, admin.user.id, state.clock.now()).await? {
        return Err(ApiError::not_found());
    }
    record(
        &state,
        &admin,
        "brokerage_plan_verified",
        id,
        json!({}),
        &mut transaction,
    )
    .await?;
    transaction.commit().await?;
    let row = admin_rows::plan(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(view(&row)))
}

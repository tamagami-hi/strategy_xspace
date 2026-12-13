use crate::admin::costs::{conflict, record};
use crate::admin::rates::{date_of, refused, text_of};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::market_event_spans::{self, NewSpan, SpanRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

const KIND: &str = "market_event_span";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanFields {
    pub first_day: String,
    pub last_day: String,
    pub source: String,
}

pub fn view(row: &SpanRow) -> Value {
    json!({
        "id": row.id,
        "first_day": row.first_day.to_string(),
        "last_day": row.last_day.to_string(),
        "source": row.source,
        "entered_by": { "username": row.entered_by_username },
        "entered_ts": unix_ms(row.entered_at),
    })
}

fn checked(fields: &SpanFields) -> Result<NewSpan<'_>, ApiError> {
    let mut problems = Vec::new();
    let first_day = date_of("first_day", &fields.first_day, &mut problems);
    let last_day = date_of("last_day", &fields.last_day, &mut problems);
    if let (Some(first), Some(last)) = (first_day, last_day)
        && last < first
    {
        problems.push(detail("last_day", "on or after the first day"));
    }
    let source = text_of("source", &fields.source, &mut problems);
    if source.contains('\0') {
        problems.push(detail("source", "must contain no NUL character"));
    }
    match (first_day, last_day) {
        (Some(first_day), Some(last_day)) if problems.is_empty() => Ok(NewSpan {
            first_day,
            last_day,
            source,
        }),
        _ => Err(refused(problems)),
    }
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = market_event_spans::list(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<SpanFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let span = checked(&fields)?;
    let mut transaction = state.pool()?.begin().await?;
    let id = market_event_spans::insert(&mut transaction, &span, admin.user.id, state.clock.now())
        .await
        .map_err(|error| conflict(error, || format!("{} to {}", span.first_day, span.last_day)))?;
    let row = market_event_spans::one(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let entered = view(&row);
    let action = "market_event_span_entered";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        Some(entered.clone()),
    )
    .await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(entered)))
}

pub async fn remove(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    let row = market_event_spans::one(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if !market_event_spans::delete(&mut transaction, id).await? {
        return Err(ApiError::not_found());
    }
    let action = "market_event_span_removed";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        Some(view(&row)),
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

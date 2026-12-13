use crate::admin::costs::{conflict, record};
use crate::admin::lots::valid_underlying;
use crate::admin::rates::{date_of, refused, text_of};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::key_page::KeyPage;
use crate::db::market_events::{self, EventRow, KINDS, NewEvent};
use crate::db::page::{Page, PageQuery};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventFields {
    pub date: String,
    pub kind: String,
    pub description: String,
    pub source: String,
    #[serde(default)]
    pub underlying: Option<String>,
}

fn checked(fields: EventFields) -> Result<NewEvent, ApiError> {
    let mut problems = Vec::new();
    let date = date_of("date", &fields.date, &mut problems);
    let kind = fields.kind.trim();
    if !KINDS.contains(&kind) {
        problems.push(detail("kind", "budget, policy, election, results or other"));
    }
    let description = text_of("description", &fields.description, &mut problems);
    if description.contains('\0') {
        problems.push(detail("description", "must contain no NUL character"));
    }
    let source = text_of("source", &fields.source, &mut problems);
    if source.contains('\0') {
        problems.push(detail("source", "must contain no NUL character"));
    }
    let underlying = fields.underlying.as_deref().map(str::trim);
    if underlying.is_some_and(|name| !valid_underlying(name) || name.contains('\0')) {
        problems.push(detail(
            "underlying",
            "absent for every underlying, or 1 to 64 characters with no space or colon",
        ));
    }
    match date {
        Some(date) if problems.is_empty() => Ok(NewEvent {
            date,
            kind: kind.to_string(),
            description: description.to_string(),
            source: source.to_string(),
            underlying: underlying.map(str::to_uppercase),
        }),
        _ => Err(refused(problems)),
    }
}

fn view(row: EventRow) -> Value {
    json!({
        "id": row.id, "date": row.date.to_string(), "kind": row.kind,
        "description": row.description, "source": row.source, "underlying": row.underlying,
        "entered_by": { "id": row.entered_by, "username": row.entered_by_username },
        "entered_ts": unix_ms(row.entered_at),
    })
}

pub async fn list(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<PageQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let page = KeyPage::parse(&query, "market_events", |id| {
        !id.is_empty()
            && id.bytes().all(|byte| byte.is_ascii_digit())
            && id.parse::<i64>().is_ok_and(|number| number > 0)
    })
    .map_err(|error| ApiError::bad_request(error.to_string()))?;
    Ok(Json(
        market_events::list(state.pool()?, &page).await?.map(view),
    ))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<EventFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let row = checked(fields)?;
    let mut transaction = state.pool()?.begin().await?;
    let inserted = market_events::insert(&mut transaction, &row, admin.user.id, state.clock.now())
        .await
        .map_err(|error| {
            conflict(error, || {
                let named = row.underlying.as_deref().unwrap_or("every underlying");
                format!("{} {} {} for {named}", row.date, row.kind, row.description)
            })
        })?;
    let id = inserted.id;
    let entered = view(inserted);
    record(
        &mut transaction,
        &state,
        &admin,
        "market_event_entered",
        ("market_event", id),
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
    let removed = market_events::remove(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    record(
        &mut transaction,
        &state,
        &admin,
        "market_event_removed",
        ("market_event", id),
        Some(view(removed)),
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/admin/events.rs"]
mod tests;

use crate::admin::costs::{conflict, rebuild_catalogue, record};
use crate::admin::rates::{date_of, refused, text_of};
use crate::admin::sessions::{clock_of, clock_text};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::special_sessions::{self, NewSpecialSession, SpecialSessionRow};
use crate::http::AppState;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Body, Ids};
use crate::jobs::market::{self, Span};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::exchange::Exchange;
use ssp_core::tables::Segment;
use time::{Date, Time};

const KIND: &str = "special_session";

#[derive(Debug, Deserialize)]
pub struct SpecialSessionFields {
    pub date: String,
    pub exchange: String,
    pub segment: String,
    pub open: String,
    pub close: String,
    pub label: String,
    pub source: String,
    pub note: Option<String>,
}

pub fn view(row: &SpecialSessionRow) -> Value {
    json!({
        "id": row.id,
        "date": row.date.to_string(),
        "exchange": row.exchange,
        "segment": row.segment,
        "open": clock_text(row.open),
        "close": clock_text(row.close),
        "label": row.label,
        "source": row.source,
        "note": row.note,
        "entered_by": { "username": row.entered_by_username },
        "entered_ts": unix_ms(row.entered_at),
    })
}

fn the_day(date: Date) -> Span {
    Span {
        from: date,
        to: Some(date),
    }
}

fn time_of(field: &str, text: &str, problems: &mut Vec<Detail>) -> Option<Time> {
    let time = clock_of(text);
    if time.is_none() {
        problems.push(detail(field, "a time of day, HH:MM or HH:MM:SS"));
    }
    time
}

fn checked(fields: &SpecialSessionFields) -> Result<NewSpecialSession<'_>, ApiError> {
    let mut problems = Vec::new();
    let date = date_of("date", &fields.date, &mut problems);
    let exchange = fields.exchange.trim();
    if Exchange::from_name(exchange).is_none() {
        problems.push(detail("exchange", "NSE or BSE"));
    }
    let segment = fields.segment.trim();
    if Segment::from_name(segment).is_none() {
        problems.push(detail("segment", "fo or cm"));
    }
    let open = time_of("open", &fields.open, &mut problems);
    let close = time_of("close", &fields.close, &mut problems);
    if let (Some(open), Some(close)) = (open, close)
        && close <= open
    {
        problems.push(detail("close", "after the open"));
    }
    let label = text_of("label", &fields.label, &mut problems);
    let source = text_of("source", &fields.source, &mut problems);
    match (date, open, close) {
        (Some(date), Some(open), Some(close)) if problems.is_empty() => Ok(NewSpecialSession {
            date,
            exchange,
            segment,
            open,
            close,
            label,
            source,
            note: fields.note.as_deref().map_or("", str::trim),
        }),
        _ => Err(refused(problems)),
    }
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = special_sessions::list(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<SpecialSessionFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let session = checked(&fields)?;
    let mut transaction = state.pool()?.begin().await?;
    let now = state.clock.now();
    let id = special_sessions::insert(&mut transaction, &session, admin.user.id, now)
        .await
        .map_err(|error| {
            conflict(error, || {
                format!(
                    "{} {} on {}",
                    session.exchange, session.segment, session.date
                )
            })
        })?;
    let row = special_sessions::one(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let entered = view(&row);
    let action = "special_session_entered";
    let target = (KIND, id);
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        target,
        Some(entered.clone()),
    )
    .await?;
    market::write_again(&mut transaction, the_day(session.date), now).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok((StatusCode::CREATED, Json(entered)))
}

pub async fn remove(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    let row = special_sessions::one(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if !special_sessions::delete(&mut transaction, id).await? {
        return Err(ApiError::not_found());
    }
    let removed = view(&row);
    let action = "special_session_removed";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        Some(removed),
    )
    .await?;
    market::write_again(&mut transaction, the_day(row.date), state.clock.now()).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

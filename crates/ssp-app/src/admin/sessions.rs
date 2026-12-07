use crate::admin::costs::{self, change, conflict, rebuild_catalogue, record, source_of};
use crate::admin::rates::{date_of, refused};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::cost_rows::{self, CostTable, MarketSessionRow, NewMarketSession};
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

const KIND: &str = "session";

#[derive(Debug, Deserialize)]
pub struct SessionFields {
    pub exchange: String,
    pub segment: String,
    pub open: String,
    pub close: String,
    pub expiring_index_close: Option<String>,
    pub effective_from: String,
    pub note: Option<String>,
}

pub fn clock_text(time: Time) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        time.hour(),
        time.minute(),
        time.second()
    )
}

pub fn clock_of(text: &str) -> Option<Time> {
    let parts: Option<Vec<u8>> = text
        .trim()
        .split(':')
        .map(|part| {
            (part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit()))
                .then(|| part.parse().ok())
                .flatten()
        })
        .collect();
    match parts?.as_slice() {
        [hour, minute] => Time::from_hms(*hour, *minute, 0).ok(),
        [hour, minute, second] => Time::from_hms(*hour, *minute, *second).ok(),
        _ => None,
    }
}

pub fn view(row: &MarketSessionRow) -> Value {
    json!({
        "id": row.id,
        "exchange": row.exchange,
        "segment": row.segment,
        "open": clock_text(row.open),
        "close": clock_text(row.close),
        "expiring_index_close": row.expiring_index_close.map(clock_text),
        "effective_from": row.effective_from.to_string(),
        "source": row.source,
        "verified": row.verified,
        "verified_ts": row.verified_at.map(unix_ms),
        "note": row.note,
    })
}

fn time_of(field: &str, text: &str, problems: &mut Vec<Detail>) -> Option<Time> {
    let time = clock_of(text);
    if time.is_none() {
        problems.push(detail(field, "a time of day, HH:MM or HH:MM:SS"));
    }
    time
}

fn checked<'a>(
    fields: &'a SessionFields,
    source: &'a str,
) -> Result<NewMarketSession<'a>, ApiError> {
    let mut problems = Vec::new();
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
    let expiring = fields
        .expiring_index_close
        .as_deref()
        .map(|text| time_of("expiring_index_close", text, &mut problems));
    if let (Some(Some(expiring)), Some(open), Some(close)) = (expiring, open, close)
        && !(open < expiring && expiring <= close)
    {
        problems.push(detail(
            "expiring_index_close",
            "after the open and not after the close",
        ));
    }
    let effective_from = date_of("effective_from", &fields.effective_from, &mut problems);
    match (open, close, effective_from) {
        (Some(open), Some(close), Some(effective_from)) if problems.is_empty() => {
            Ok(NewMarketSession {
                exchange,
                segment,
                open,
                close,
                expiring_index_close: expiring.flatten(),
                effective_from,
                source,
                note: fields.note.as_deref().map_or("", str::trim),
            })
        }
        _ => Err(refused(problems)),
    }
}

fn key(session: &NewMarketSession<'_>) -> String {
    format!(
        "{} {} from {}",
        session.exchange, session.segment, session.effective_from
    )
}

type Hours<'a> = (&'a str, &'a str, Time, Time, Option<Time>, Date);

fn hours_of(row: &MarketSessionRow) -> Hours<'_> {
    (
        row.exchange.as_str(),
        row.segment.as_str(),
        row.open,
        row.close,
        row.expiring_index_close,
        row.effective_from,
    )
}

fn from_on(date: Date) -> Span {
    Span {
        from: date,
        to: None,
    }
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = cost_rows::sessions(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<SessionFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let source = source_of(&admin);
    let session = checked(&fields, &source)?;
    let mut transaction = state.pool()?.begin().await?;
    let id = cost_rows::insert_session(&mut transaction, &session)
        .await
        .map_err(|error| conflict(error, || key(&session)))?;
    let row = cost_rows::session(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let entered = view(&row);
    let action = "session_entered";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        Some(entered.clone()),
    )
    .await?;
    let from = session.effective_from;
    market::write_again(&mut transaction, from_on(from), state.clock.now()).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok((StatusCode::CREATED, Json(entered)))
}

pub async fn change_row(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(fields): Body<SessionFields>,
) -> Result<Json<Value>, ApiError> {
    let source = source_of(&admin);
    let session = checked(&fields, &source)?;
    let mut transaction = state.pool()?.begin().await?;
    let was = cost_rows::session(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    cost_rows::change_session(&mut transaction, id, &session)
        .await
        .map_err(|error| conflict(error, || key(&session)))?;
    let row = cost_rows::session(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let now = view(&row);
    let changed = change(view(&was), &now);
    record(
        &mut transaction,
        &state,
        &admin,
        "session_changed",
        (KIND, id),
        changed,
    )
    .await?;
    if hours_of(&was) != hours_of(&row) {
        let from = was.effective_from.min(row.effective_from);
        market::write_again(&mut transaction, from_on(from), state.clock.now()).await?;
    }
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(Json(now))
}

pub async fn verify(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<Json<Value>, ApiError> {
    costs::verify(&state, &admin, CostTable::MarketSessions, KIND, id).await?;
    let mut connection = state.pool()?.acquire().await?;
    let row = cost_rows::session(&mut connection, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(view(&row)))
}

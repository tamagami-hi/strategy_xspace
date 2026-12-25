use crate::admin::rates::{date_of, refused, text_of};
use crate::auth::login::actor_event;
use crate::auth::session::Admin;
use crate::db::{audit, cost_rows, settings};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Body;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::json;
use ssp_core::archive::chain::header::IST;
use time::{Date, Duration, Month};

const CHARGES_CHANGE_FROM: [Month; 2] = [Month::April, Month::October];
const LOOK_BEFORE: Duration = Duration::days(7);
const LOOK_AFTER: Duration = Duration::days(45);

#[derive(Debug, Deserialize)]
pub struct LookFields {
    pub exchange: String,
    pub from: String,
}

pub fn days_to_look(today: Date) -> Option<(Date, Date)> {
    CHARGES_CHANGE_FROM
        .into_iter()
        .filter_map(|month| Date::from_calendar_date(today.year(), month, 1).ok())
        .map(|from| (from, from + LOOK_AFTER))
        .find(|(from, to)| (*from - LOOK_BEFORE..=*to).contains(&today))
}

pub async fn nothing_changed(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<LookFields>,
) -> Result<StatusCode, ApiError> {
    let mut problems = Vec::new();
    let exchange = text_of("exchange", &fields.exchange, &mut problems);
    let from = date_of("from", &fields.from, &mut problems);
    let Some(from) = from.filter(|_| problems.is_empty()) else {
        return Err(refused(problems));
    };
    let gone = || {
        ApiError::conflict(format!(
            "{exchange}'s charges from {from} do not wait to be looked at: read the page again"
        ))
    };
    let now = state.clock.now();
    let due = days_to_look(now.to_offset(IST).date()).filter(|days| days.0 == from);
    let days = due.ok_or_else(gone)?;
    let mut transaction = state.pool()?.begin().await?;
    settings::lock(&mut transaction).await?;
    let waiting = cost_rows::exchanges_to_look_at(&mut *transaction, days).await?;
    if !waiting.iter().any(|name| name == exchange) {
        return Err(gone());
    }
    let key = format!("{}{exchange}", settings::CHARGES_LOOKED_AT);
    let value = json!(from.to_string());
    settings::keep(&mut transaction, &key, &value, admin.user.id, now).await?;
    let mut event = actor_event(
        &admin.user,
        "charges_looked_at",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("charges");
    event.target_id = Some(exchange.to_string());
    event.detail =
        Some(json!({ "exchange": exchange, "from": from.to_string(), "to": days.1.to_string() }));
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

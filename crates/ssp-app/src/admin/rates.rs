use crate::admin::percent;
use crate::auth::login::{actor_event, detail, unix_ms};
use crate::auth::session::{Admin, SignedIn};
use crate::db::admin_rows::RowError;
use crate::db::audit;
use crate::db::rate_rows::{self, RateRow};
use crate::http::AppState;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Body, Ids};
use crate::jobs::market::{self, Span};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::layout::parse_date;
use time::Date;

#[derive(Debug, Deserialize)]
pub struct NewRate {
    pub effective_from: String,
    pub rate_pct: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RateCorrection {
    pub rate_pct: String,
    pub note: String,
}

pub fn date_of(field: &str, text: &str, problems: &mut Vec<Detail>) -> Option<Date> {
    let date = parse_date(text.trim());
    if date.is_none() {
        problems.push(detail(field, "not a date (YYYY-MM-DD)"));
    }
    date
}

pub fn ppb_of(field: &str, text: &str, problems: &mut Vec<Detail>) -> Option<i64> {
    percent::ppb(text)
        .map_err(|error| problems.push(detail(field, &error.to_string())))
        .ok()
}

pub fn text_of<'a>(field: &str, text: &'a str, problems: &mut Vec<Detail>) -> &'a str {
    let text = text.trim();
    if text.is_empty() {
        problems.push(detail(field, "required"));
    }
    text
}

pub fn refused(problems: Vec<Detail>) -> ApiError {
    ApiError::validation("the entry is refused", problems)
}

pub fn rate_view(row: &RateRow) -> Value {
    json!({
        "id": row.id,
        "effective_from": row.effective_from.to_string(),
        "rate_pct": percent::text(row.rate_ppb),
        "rate_ppb": row.rate_ppb,
        "source": row.source,
        "entered_by": row.entered_by.map(|id| json!({ "id": id, "username": row.entered_by_username })),
        "entered_ts": unix_ms(row.entered_at),
        "note": row.note,
        "verified": row.verified_at.map(|at| {
            let by = json!({ "id": row.verified_by, "username": row.verified_by_username });
            json!({ "by": by, "ts": unix_ms(at) })
        }),
        "evidence": row.evidence.as_ref().map(|evidence| &evidence.0),
    })
}

async fn write_days_again(
    state: &AppState,
    effective_from: Date,
    transaction: &mut sqlx::PgConnection,
) -> sqlx::Result<()> {
    let next = rate_rows::next_rate_after(transaction, effective_from).await?;
    let span = Span {
        from: effective_from,
        to: next.and_then(Date::previous_day),
    };
    market::write_again(transaction, span, state.clock.now()).await
}

pub(crate) async fn record(
    state: &AppState,
    admin: &SignedIn,
    action: &str,
    target: (&str, String),
    detail: Value,
    transaction: &mut sqlx::PgConnection,
) -> sqlx::Result<()> {
    let mut event = actor_event(&admin.user, action, &admin.access_email, &admin.client);
    event.target_kind = Some(target.0);
    event.target_id = Some(target.1);
    event.detail = Some(detail);
    audit::record(transaction, &event, state.clock.now()).await
}

pub async fn list_rates(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = rate_rows::rates(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(rate_view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn enter_rate(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(rate): Body<NewRate>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let mut problems = Vec::new();
    let date = date_of("effective_from", &rate.effective_from, &mut problems);
    let ppb = ppb_of("rate_pct", &rate.rate_pct, &mut problems);
    let (Some(date), Some(ppb)) = (date, ppb) else {
        return Err(refused(problems));
    };
    let note = rate
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty());
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    let now = state.clock.now();
    let id =
        match rate_rows::insert_rate(&mut transaction, date, ppb, admin.user.id, note, now).await {
            Ok(id) => id,
            Err(RowError::Taken) => {
                return Err(ApiError::conflict(format!(
                    "a rate is entered from {date}; correct it instead"
                )));
            }
            Err(RowError::Database(error)) => return Err(error.into()),
        };
    let detail = json!({ "effective_from": date.to_string(), "rate_ppb": ppb });
    let target = ("risk_free_rate", id.to_string());
    record(
        &state,
        &admin,
        "risk_free_rate_entered",
        target,
        detail,
        &mut transaction,
    )
    .await?;
    write_days_again(&state, date, &mut transaction).await?;
    transaction.commit().await?;
    let row = rate_rows::rate(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok((StatusCode::CREATED, Json(rate_view(&row))))
}

pub async fn correct_rate(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(correction): Body<RateCorrection>,
) -> Result<Json<Value>, ApiError> {
    let mut problems = Vec::new();
    let ppb = ppb_of("rate_pct", &correction.rate_pct, &mut problems);
    let note = correction.note.trim();
    if note.is_empty() {
        problems.push(detail("note", "a correction needs a note"));
    }
    let Some(ppb) = ppb.filter(|_| problems.is_empty()) else {
        return Err(refused(problems));
    };
    let pool = state.pool()?;
    let old = rate_rows::rate(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let mut transaction = pool.begin().await?;
    rate_rows::correct_rate(&mut transaction, id, ppb, note, admin.user.id).await?;
    let detail = json!({ "from_ppb": old.rate_ppb, "to_ppb": ppb, "note": note });
    let target = ("risk_free_rate", id.to_string());
    record(
        &state,
        &admin,
        "risk_free_rate_corrected",
        target,
        detail,
        &mut transaction,
    )
    .await?;
    write_days_again(&state, old.effective_from, &mut transaction).await?;
    transaction.commit().await?;
    let row = rate_rows::rate(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(rate_view(&row)))
}

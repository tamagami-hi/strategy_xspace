use crate::admin::rates::{date_of, record, refused, text_of};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::{Admin, SignedIn};
use crate::db::admin_rows::{self, DayTable, HolidayRow, NewDay, RowError};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::exchange::Exchange;
use time::Weekday;

#[derive(Debug, Deserialize)]
pub struct NewHoliday {
    pub date: String,
    pub exchange: String,
    pub description: String,
    pub source: String,
}

struct DayForm {
    table: DayTable,
    other: DayTable,
    target: &'static str,
    entered: &'static str,
    removed: &'static str,
    weekend_only: bool,
}

impl DayForm {
    fn what(table: DayTable) -> &'static str {
        match table {
            DayTable::Holidays => "a holiday",
            DayTable::WeekendSessions => "a full weekend session",
        }
    }
}

fn day_view(row: &HolidayRow) -> Value {
    json!({
        "id": row.id,
        "date": row.date.to_string(),
        "exchange": row.exchange,
        "description": row.description,
        "source": row.source,
        "entered_by": { "username": row.entered_by_username },
        "entered_ts": unix_ms(row.entered_at),
    })
}

async fn list(state: &AppState, form: &DayForm) -> Result<Json<Value>, ApiError> {
    let rows = admin_rows::holidays(state.pool()?, form.table).await?;
    let items: Vec<Value> = rows.iter().map(day_view).collect();
    Ok(Json(json!({ "items": items })))
}

async fn add(
    state: &AppState,
    admin: &SignedIn,
    form: &DayForm,
    day: &NewHoliday,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let mut problems = Vec::new();
    let date = date_of("date", &day.date, &mut problems);
    let weekday = date.map(|date| date.weekday());
    let weekend = matches!(weekday, Some(Weekday::Saturday | Weekday::Sunday));
    if form.weekend_only && weekday.is_some() && !weekend {
        problems.push(detail("date", "a Saturday or a Sunday"));
    }
    let exchange = Exchange::from_name(day.exchange.trim());
    if exchange.is_none() {
        problems.push(detail("exchange", "NSE or BSE"));
    }
    let description = text_of("description", &day.description, &mut problems);
    let source = text_of("source", &day.source, &mut problems);
    let (Some(date), Some(exchange), true) = (date, exchange, problems.is_empty()) else {
        return Err(refused(problems));
    };
    let name = exchange.name();
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    if admin_rows::day_entered(&mut transaction, form.other, date, name).await? {
        let other = DayForm::what(form.other);
        return Err(ApiError::conflict(format!("{date} is {other} of {name}")));
    }
    let new = NewDay {
        date,
        exchange: name,
        description,
        source,
        entered_by: admin.user.id,
        now: state.clock.now(),
    };
    let id = match admin_rows::insert_holiday(&mut transaction, form.table, new).await {
        Ok(id) => id,
        Err(RowError::Taken) => {
            let what = DayForm::what(form.table);
            return Err(ApiError::conflict(format!(
                "{date} is already {what} of {name}"
            )));
        }
        Err(RowError::Database(error)) => return Err(error.into()),
    };
    let detail = json!({ "date": date.to_string(), "exchange": name });
    let target = (form.target, id.to_string());
    record(state, admin, form.entered, target, detail, &mut transaction).await?;
    transaction.commit().await?;
    let rows = admin_rows::holidays(pool, form.table).await?;
    let row = rows
        .iter()
        .find(|row| row.id == id)
        .ok_or_else(ApiError::not_found)?;
    Ok((StatusCode::CREATED, Json(day_view(row))))
}

async fn remove(
    state: &AppState,
    admin: &SignedIn,
    form: &DayForm,
    id: i64,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    let (date, exchange) = admin_rows::delete_holiday(&mut transaction, form.table, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let detail = json!({ "date": date.to_string(), "exchange": exchange });
    let target = (form.target, id.to_string());
    record(state, admin, form.removed, target, detail, &mut transaction).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

const HOLIDAYS: DayForm = DayForm {
    table: DayTable::Holidays,
    other: DayTable::WeekendSessions,
    target: "exchange_holiday",
    entered: "holiday_entered",
    removed: "holiday_removed",
    weekend_only: false,
};

const WEEKEND: DayForm = DayForm {
    table: DayTable::WeekendSessions,
    other: DayTable::Holidays,
    target: "full_weekend_session",
    entered: "weekend_session_entered",
    removed: "weekend_session_removed",
    weekend_only: true,
};

pub async fn holidays(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    list(&state, &HOLIDAYS).await
}

pub async fn enter_holiday(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(day): Body<NewHoliday>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    add(&state, &admin, &HOLIDAYS, &day).await
}

pub async fn remove_holiday(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<StatusCode, ApiError> {
    remove(&state, &admin, &HOLIDAYS, id).await
}

pub async fn weekend(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    list(&state, &WEEKEND).await
}

pub async fn enter_weekend(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(day): Body<NewHoliday>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    add(&state, &admin, &WEEKEND, &day).await
}

pub async fn remove_weekend(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<StatusCode, ApiError> {
    remove(&state, &admin, &WEEKEND, id).await
}

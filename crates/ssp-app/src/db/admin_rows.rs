use sqlx::{FromRow, PgConnection, PgPool};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct HolidayRow {
    pub id: i64,
    pub date: Date,
    pub exchange: String,
    pub description: String,
    pub source: String,
    pub entered_by_username: String,
    pub entered_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct PlanRow {
    pub id: i64,
    pub name: String,
    pub instrument_kind: String,
    pub per_order_paise: Option<i64>,
    pub pct_ppb: Option<i64>,
    pub cap_paise: Option<i64>,
    pub effective_from: Date,
    pub source: String,
    pub verified: bool,
    pub verified_at: Option<OffsetDateTime>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPlan<'a> {
    pub name: &'a str,
    pub instrument_kind: &'a str,
    pub per_order_paise: Option<i64>,
    pub pct_ppb: Option<i64>,
    pub cap_paise: Option<i64>,
    pub effective_from: Date,
    pub source: &'a str,
    pub note: &'a str,
}

#[derive(Debug, thiserror::Error)]
pub enum RowError {
    #[error("a row with that key exists")]
    Taken,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub fn taken(error: sqlx::Error) -> RowError {
    match error {
        sqlx::Error::Database(database) if database.is_unique_violation() => RowError::Taken,
        other => RowError::Database(other),
    }
}

pub async fn plan_exists(pool: &PgPool, id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar("select exists (select 1 from brokerage_plans where id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayTable {
    Holidays,
    WeekendSessions,
}

impl DayTable {
    pub fn name(self) -> &'static str {
        match self {
            Self::Holidays => "exchange_holidays",
            Self::WeekendSessions => "full_weekend_sessions",
        }
    }
}

pub async fn holidays(pool: &PgPool, table: DayTable) -> sqlx::Result<Vec<HolidayRow>> {
    let name = table.name();
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select h.id, h.date, h.exchange, h.description, h.source, \
         u.username as entered_by_username, h.entered_at from {name} h \
         join users u on u.id = h.entered_by order by h.date, h.exchange"
    )))
    .fetch_all(pool)
    .await
}

pub async fn holiday_counts(pool: &PgPool, from: i32) -> sqlx::Result<Vec<(i32, String, i64)>> {
    sqlx::query_as(
        "select extract(year from date)::int4 as year, exchange, count(*) \
         from exchange_holidays where date >= make_date($1, 1, 1) group by year, exchange",
    )
    .bind(from)
    .fetch_all(pool)
    .await
}

pub async fn day_entered(
    connection: &mut PgConnection,
    table: DayTable,
    date: Date,
    exchange: &str,
) -> sqlx::Result<bool> {
    let name = table.name();
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select exists (select 1 from {name} where date = $1 and exchange = $2)"
    )))
    .bind(date)
    .bind(exchange)
    .fetch_one(connection)
    .await
}

pub struct NewDay<'a> {
    pub date: Date,
    pub exchange: &'a str,
    pub description: &'a str,
    pub source: &'a str,
    pub entered_by: Uuid,
    pub now: OffsetDateTime,
}

pub async fn insert_holiday(
    connection: &mut PgConnection,
    table: DayTable,
    day: NewDay<'_>,
) -> Result<i64, RowError> {
    let name = table.name();
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "insert into {name} (date, exchange, description, source, entered_by, \
         entered_at) values ($1, $2, $3, $4, $5, $6) returning id"
    )))
    .bind(day.date)
    .bind(day.exchange)
    .bind(day.description)
    .bind(day.source)
    .bind(day.entered_by)
    .bind(day.now)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn delete_holiday(
    connection: &mut PgConnection,
    table: DayTable,
    id: i64,
) -> sqlx::Result<Option<(Date, String)>> {
    let name = table.name();
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "delete from {name} where id = $1 returning date, exchange"
    )))
    .bind(id)
    .fetch_optional(connection)
    .await
}

const PLANS: &str = "select id, name, instrument_kind, per_order_paise, pct_ppb, cap_paise, \
    effective_from, source, verified, verified_at, note from brokerage_plans";

pub async fn plans(pool: &PgPool) -> sqlx::Result<Vec<PlanRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PLANS} order by name, instrument_kind, effective_from"
    )))
    .fetch_all(pool)
    .await
}

pub async fn plan(pool: &PgPool, id: i64) -> sqlx::Result<Option<PlanRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{PLANS} where id = $1")))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn insert_plan(
    connection: &mut PgConnection,
    plan: &NewPlan<'_>,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into brokerage_plans (name, instrument_kind, per_order_paise, pct_ppb, cap_paise, \
         effective_from, source, note) values ($1, $2, $3, $4, $5, $6, $7, $8) returning id",
    )
    .bind(plan.name)
    .bind(plan.instrument_kind)
    .bind(plan.per_order_paise)
    .bind(plan.pct_ppb)
    .bind(plan.cap_paise)
    .bind(plan.effective_from)
    .bind(plan.source)
    .bind(plan.note)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn change_plan(
    connection: &mut PgConnection,
    id: i64,
    plan: &NewPlan<'_>,
) -> Result<bool, RowError> {
    let changed = sqlx::query(
        "update brokerage_plans set name = $2, instrument_kind = $3, per_order_paise = $4, \
         pct_ppb = $5, cap_paise = $6, effective_from = $7, source = $8, note = $9, \
         verified = false, verified_by = null, verified_at = null where id = $1",
    )
    .bind(id)
    .bind(plan.name)
    .bind(plan.instrument_kind)
    .bind(plan.per_order_paise)
    .bind(plan.pct_ppb)
    .bind(plan.cap_paise)
    .bind(plan.effective_from)
    .bind(plan.source)
    .bind(plan.note)
    .execute(connection)
    .await
    .map_err(taken)?;
    Ok(changed.rows_affected() == 1)
}

pub async fn verify_plan(
    connection: &mut PgConnection,
    id: i64,
    by: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let verified = sqlx::query(
        "update brokerage_plans set verified = true, verified_by = $2, verified_at = $3 \
         where id = $1",
    )
    .bind(id)
    .bind(by)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(verified.rows_affected() == 1)
}

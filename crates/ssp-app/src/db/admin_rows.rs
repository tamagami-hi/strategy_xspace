use sqlx::{FromRow, PgConnection, PgPool};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct RateRow {
    pub id: i64,
    pub effective_from: Date,
    pub rate_ppb: i64,
    pub entered_by: Uuid,
    pub entered_by_username: String,
    pub entered_at: OffsetDateTime,
    pub note: Option<String>,
}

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

const RATES: &str = "select r.id, r.effective_from, r.rate_ppb, r.entered_by, \
    u.username as entered_by_username, r.entered_at, r.note \
    from risk_free_rates r join users u on u.id = r.entered_by";

pub async fn rates(pool: &PgPool) -> sqlx::Result<Vec<RateRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{RATES} order by r.effective_from desc, r.id desc"
    )))
    .fetch_all(pool)
    .await
}

pub async fn rate(pool: &PgPool, id: i64) -> sqlx::Result<Option<RateRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{RATES} where r.id = $1")))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn newest_rate_entry(pool: &PgPool) -> sqlx::Result<Option<OffsetDateTime>> {
    sqlx::query_scalar("select max(entered_at) from risk_free_rates")
        .fetch_one(pool)
        .await
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct NewestRate {
    pub effective_from: Date,
    pub rate_ppb: i64,
    pub entered_at: OffsetDateTime,
}

pub async fn newest_rate(pool: &PgPool) -> sqlx::Result<Option<NewestRate>> {
    sqlx::query_as(
        "select effective_from, rate_ppb, entered_at from risk_free_rates \
         order by effective_from desc limit 1",
    )
    .fetch_optional(pool)
    .await
}

pub async fn insert_rate(
    connection: &mut PgConnection,
    effective_from: Date,
    rate_ppb: i64,
    entered_by: Uuid,
    note: Option<&str>,
    now: OffsetDateTime,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at, note) \
         values ($1, $2, $3, $4, $5) returning id",
    )
    .bind(effective_from)
    .bind(rate_ppb)
    .bind(entered_by)
    .bind(now)
    .bind(note)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn correct_rate(
    connection: &mut PgConnection,
    id: i64,
    rate_ppb: i64,
    note: &str,
) -> sqlx::Result<bool> {
    let corrected =
        sqlx::query("update risk_free_rates set rate_ppb = $2, note = $3 where id = $1")
            .bind(id)
            .bind(rate_ppb)
            .bind(note)
            .execute(connection)
            .await?;
    Ok(corrected.rows_affected() == 1)
}

pub async fn next_rate_after(
    connection: &mut PgConnection,
    effective_from: Date,
) -> sqlx::Result<Option<Date>> {
    sqlx::query_scalar("select min(effective_from) from risk_free_rates where effective_from > $1")
        .bind(effective_from)
        .fetch_one(connection)
        .await
}

pub async fn plan_exists(pool: &PgPool, id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar("select exists (select 1 from brokerage_plans where id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
}

pub async fn holidays(pool: &PgPool) -> sqlx::Result<Vec<HolidayRow>> {
    sqlx::query_as(
        "select h.id, h.date, h.exchange, h.description, h.source, \
         u.username as entered_by_username, h.entered_at from exchange_holidays h \
         join users u on u.id = h.entered_by order by h.date, h.exchange",
    )
    .fetch_all(pool)
    .await
}

pub async fn insert_holiday(
    connection: &mut PgConnection,
    date: Date,
    exchange: &str,
    description: &str,
    source: &str,
    entered_by: Uuid,
    now: OffsetDateTime,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into exchange_holidays (date, exchange, description, source, entered_by, \
         entered_at) values ($1, $2, $3, $4, $5, $6) returning id",
    )
    .bind(date)
    .bind(exchange)
    .bind(description)
    .bind(source)
    .bind(entered_by)
    .bind(now)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn delete_holiday(
    connection: &mut PgConnection,
    id: i64,
) -> sqlx::Result<Option<(Date, String)>> {
    sqlx::query_as("delete from exchange_holidays where id = $1 returning date, exchange")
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

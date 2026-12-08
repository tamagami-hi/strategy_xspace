use crate::db::admin_rows::{RowError, taken};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgPool};
use ssp_core::tables::RiskFreeRateRow;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub const ADMIN: &str = "admin";
pub const RBI_IMPORT: &str = "rbi_import";

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct RateRow {
    pub id: i64,
    pub effective_from: Date,
    pub rate_ppb: i64,
    pub source: String,
    pub entered_by: Option<Uuid>,
    pub entered_by_username: Option<String>,
    pub entered_at: OffsetDateTime,
    pub note: Option<String>,
    pub verified_by: Option<Uuid>,
    pub verified_by_username: Option<String>,
    pub verified_at: Option<OffsetDateTime>,
    pub evidence: Option<Json<Value>>,
}

const RATES: &str = "select r.id, r.effective_from, r.rate_ppb, r.source, r.entered_by, \
    u.username as entered_by_username, r.entered_at, r.note, \
    r.verified_by, v.username as verified_by_username, r.verified_at, r.evidence \
    from risk_free_rates r left join users u on u.id = r.entered_by \
    left join users v on v.id = r.verified_by";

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

pub async fn newest_admin_entry(pool: &PgPool) -> sqlx::Result<Option<OffsetDateTime>> {
    sqlx::query_scalar("select max(entered_at) from risk_free_rates where source = 'admin'")
        .fetch_one(pool)
        .await
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct NewestRate {
    pub effective_from: Date,
    pub rate_ppb: i64,
    pub entered_at: OffsetDateTime,
    pub source: String,
    pub verified: bool,
}

pub async fn newest_rate(pool: &PgPool) -> sqlx::Result<Option<NewestRate>> {
    sqlx::query_as(
        "select effective_from, rate_ppb, entered_at, source, verified_at is not null \
         as verified from risk_free_rates order by effective_from desc limit 1",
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

pub async fn insert_imported(
    connection: &mut PgConnection,
    effective_from: Date,
    rate_ppb: i64,
    note: &str,
    evidence: &Value,
    now: OffsetDateTime,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into risk_free_rates (effective_from, rate_ppb, source, entered_by, entered_at, \
         note, evidence) values ($1, $2, 'rbi_import', null, $3, $4, $5) returning id",
    )
    .bind(effective_from)
    .bind(rate_ppb)
    .bind(now)
    .bind(note)
    .bind(evidence)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn correct_rate(
    connection: &mut PgConnection,
    id: i64,
    rate_ppb: i64,
    note: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let corrected = sqlx::query(
        "update risk_free_rates set rate_ppb = $2, note = $3, source = 'admin', \
         entered_by = case when source = 'admin' then entered_by else $4 end, \
         verified_by = null, verified_at = null where id = $1",
    )
    .bind(id)
    .bind(rate_ppb)
    .bind(note)
    .bind(by)
    .execute(connection)
    .await?;
    Ok(corrected.rows_affected() == 1)
}

pub async fn verify_imported(
    connection: &mut PgConnection,
    id: i64,
    by: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let verified = sqlx::query(
        "update risk_free_rates set verified_by = $2, verified_at = $3 \
         where id = $1 and source = 'rbi_import'",
    )
    .bind(id)
    .bind(by)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(verified.rows_affected() == 1)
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

pub async fn lock(connection: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("lock table risk_free_rates in share row exclusive mode")
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn table(connection: &mut PgConnection) -> sqlx::Result<Vec<RiskFreeRateRow>> {
    let rows: Vec<(i64, Date, i64)> = sqlx::query_as(
        "select id, effective_from, rate_ppb from risk_free_rates order by effective_from, id",
    )
    .fetch_all(connection)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, effective_from, rate_ppb)| RiskFreeRateRow {
            id,
            effective_from,
            rate_ppb,
        })
        .collect())
}

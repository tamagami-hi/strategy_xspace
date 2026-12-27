use crate::db::admin_rows::RowError;
use crate::db::key_page::KeyPage;
use crate::db::page::Page;
use sqlx::{FromRow, PgConnection, PgPool};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub const KINDS: [&str; 5] = ["budget", "policy", "election", "results", "other"];

#[derive(Debug, PartialEq, Eq)]
pub struct NewEvent {
    pub date: Date,
    pub kind: String,
    pub description: String,
    pub source: String,
    pub underlying: Option<String>,
}

#[derive(Debug, FromRow)]
pub struct EventRow {
    pub id: i64,
    pub date: Date,
    pub kind: String,
    pub description: String,
    pub source: String,
    pub underlying: Option<String>,
    pub entered_by: Uuid,
    pub entered_by_username: String,
    pub entered_at: OffsetDateTime,
}

const EVENTS: &str = "select e.id, e.date, e.kind, e.description, e.source, e.underlying, \
    e.entered_by, u.username as entered_by_username, e.entered_at from market_events e \
    join users u on u.id = e.entered_by";

pub async fn list(pool: &PgPool, page: &KeyPage) -> sqlx::Result<Page<EventRow>> {
    let after = page.after.as_deref().and_then(|id| id.parse::<i64>().ok());
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EVENTS} where ($1::bigint is null or e.id < $1) order by e.id desc limit $2"
    )))
    .bind(after)
    .bind(page.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total = sqlx::query_scalar("select count(*) from market_events")
        .fetch_one(pool)
        .await?;
    Ok(page.finish(rows, total, |row: &EventRow| row.id.to_string()))
}

pub async fn insert(
    connection: &mut PgConnection,
    row: &NewEvent,
    actor: Uuid,
    now: OffsetDateTime,
) -> Result<EventRow, RowError> {
    let id: i64 = sqlx::query_scalar(
        "insert into market_events (date, kind, description, source, underlying, entered_by, \
         entered_at) values ($1, $2, $3, $4, $5, $6, $7) returning id",
    )
    .bind(row.date)
    .bind(&row.kind)
    .bind(&row.description)
    .bind(&row.source)
    .bind(&row.underlying)
    .bind(actor)
    .bind(now)
    .fetch_one(&mut *connection)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(database) if database.is_unique_violation() => RowError::Taken,
        other => RowError::Database(other),
    })?;
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{EVENTS} where e.id = $1")))
            .bind(id)
            .fetch_one(connection)
            .await?,
    )
}

pub async fn remove(connection: &mut PgConnection, id: i64) -> sqlx::Result<Option<EventRow>> {
    sqlx::query_as(
        "with gone as (delete from market_events where id = $1 returning *) \
         select e.id, e.date, e.kind, e.description, e.source, e.underlying, e.entered_by, \
         u.username as entered_by_username, e.entered_at from gone e \
         join users u on u.id = e.entered_by",
    )
    .bind(id)
    .fetch_optional(connection)
    .await
}

#[derive(Debug, FromRow)]
pub struct DayEvent {
    pub kind: String,
    pub description: String,
}

pub async fn of_day(pool: &PgPool, date: Date, underlying: &str) -> sqlx::Result<Vec<DayEvent>> {
    sqlx::query_as(
        "select kind, description from market_events \
         where date = $1 and (underlying is null or underlying = $2) order by id",
    )
    .bind(date)
    .bind(underlying)
    .fetch_all(pool)
    .await
}

#[derive(Debug, FromRow)]
pub struct NamedDay {
    pub date: Date,
    pub description: String,
}

pub async fn named_days(pool: &PgPool, underlying: &str) -> sqlx::Result<Vec<NamedDay>> {
    sqlx::query_as(
        "select date, description from market_events \
         where underlying is null or underlying = $1 order by date, id",
    )
    .bind(underlying)
    .fetch_all(pool)
    .await
}

#[derive(Debug, Clone, FromRow)]
pub struct Entry {
    pub date: Date,
    pub kind: String,
    pub description: String,
    pub underlying: Option<String>,
}

pub async fn entries(pool: &PgPool) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as(
        "select date, kind, description, underlying from market_events order by date, id",
    )
    .fetch_all(pool)
    .await
}

pub async fn has_year(pool: &PgPool, year: i32) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from market_events where extract(year from date) = $1)",
    )
    .bind(year)
    .fetch_one(pool)
    .await
}

use crate::db::admin_rows::{RowError, taken};
use sqlx::{FromRow, PgConnection, PgPool};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct SpanRow {
    pub id: i64,
    pub first_day: Date,
    pub last_day: Date,
    pub source: String,
    pub entered_by_username: String,
    pub entered_at: OffsetDateTime,
}

pub struct NewSpan<'a> {
    pub first_day: Date,
    pub last_day: Date,
    pub source: &'a str,
}

const SELECT: &str = "select s.id, s.first_day, s.last_day, s.source, \
    u.username as entered_by_username, s.entered_at from market_event_spans s \
    join users u on u.id = s.entered_by";

pub async fn list(pool: &PgPool) -> sqlx::Result<Vec<SpanRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} order by s.first_day desc, s.last_day desc"
    )))
    .fetch_all(pool)
    .await
}

pub async fn one(connection: &mut PgConnection, id: i64) -> sqlx::Result<Option<SpanRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} where s.id = $1")))
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub async fn insert(
    connection: &mut PgConnection,
    span: &NewSpan<'_>,
    entered_by: Uuid,
    now: OffsetDateTime,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into market_event_spans (first_day, last_day, source, entered_by, entered_at) \
         values ($1, $2, $3, $4, $5) returning id",
    )
    .bind(span.first_day)
    .bind(span.last_day)
    .bind(span.source)
    .bind(entered_by)
    .bind(now)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn delete(connection: &mut PgConnection, id: i64) -> sqlx::Result<bool> {
    let removed = sqlx::query("delete from market_event_spans where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(removed.rows_affected() == 1)
}

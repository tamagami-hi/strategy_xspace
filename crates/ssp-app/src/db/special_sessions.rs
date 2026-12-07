use crate::db::admin_rows::{RowError, taken};
use sqlx::{FromRow, PgConnection, PgPool};
use time::{Date, OffsetDateTime, Time};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct SpecialSessionRow {
    pub id: i64,
    pub date: Date,
    pub exchange: String,
    pub segment: String,
    pub open: Time,
    pub close: Time,
    pub label: String,
    pub source: String,
    pub note: String,
    pub entered_by_username: String,
    pub entered_at: OffsetDateTime,
}

pub struct NewSpecialSession<'a> {
    pub date: Date,
    pub exchange: &'a str,
    pub segment: &'a str,
    pub open: Time,
    pub close: Time,
    pub label: &'a str,
    pub source: &'a str,
    pub note: &'a str,
}

const SELECT: &str = "select s.id, s.date, s.exchange, s.segment, s.open, s.close, s.label, \
    s.source, s.note, u.username as entered_by_username, s.entered_at from special_sessions s \
    join users u on u.id = s.entered_by";

pub async fn list(pool: &PgPool) -> sqlx::Result<Vec<SpecialSessionRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} order by s.date desc, s.exchange, s.segment"
    )))
    .fetch_all(pool)
    .await
}

pub async fn one(
    connection: &mut PgConnection,
    id: i64,
) -> sqlx::Result<Option<SpecialSessionRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} where s.id = $1")))
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub async fn insert(
    connection: &mut PgConnection,
    session: &NewSpecialSession<'_>,
    entered_by: Uuid,
    now: OffsetDateTime,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into special_sessions (date, exchange, segment, open, close, label, source, note, \
         entered_by, entered_at) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) returning id",
    )
    .bind(session.date)
    .bind(session.exchange)
    .bind(session.segment)
    .bind(session.open)
    .bind(session.close)
    .bind(session.label)
    .bind(session.source)
    .bind(session.note)
    .bind(entered_by)
    .bind(now)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn delete(connection: &mut PgConnection, id: i64) -> sqlx::Result<bool> {
    let removed = sqlx::query("delete from special_sessions where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(removed.rows_affected() == 1)
}

use crate::db::admin_rows::{RowError, taken};
use crate::db::tables::TablesError;
use sqlx::{FromRow, PgConnection, PgPool};
use ssp_core::splits::{SplitEvent, SplitKind, StockSplit};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

const TABLE: &str = "stock_splits";

type Columns = (
    i64,
    String,
    Date,
    i32,
    i32,
    Option<String>,
    bool,
    Option<String>,
);

pub async fn rows(pool: &PgPool) -> Result<Vec<StockSplit>, TablesError> {
    let rows: Vec<Columns> = sqlx::query_as(
        "select id, symbol, first_day, new_shares, old_shares, kind, confirmed_at is not null, event \
         from stock_splits where removed_at is null order by symbol, first_day",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(
            |(id, symbol, first_day, new_shares, old_shares, kind, confirmed, event)| {
                let unknown = |what, value| TablesError::Unknown {
                    table: TABLE,
                    id,
                    what,
                    value,
                };
                let known = |kind: String| {
                    SplitKind::from_name(&kind).ok_or_else(|| unknown("kind of split", kind))
                };
                let happened = |event: String| {
                    SplitEvent::from_name(&event).ok_or_else(|| unknown("event", event))
                };
                Ok(StockSplit {
                    id,
                    symbol,
                    first_day,
                    new_shares,
                    old_shares,
                    kind: kind.map(known).transpose()?,
                    confirmed,
                    event: event.map(happened).transpose()?,
                })
            },
        )
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct SplitRow {
    pub id: i64,
    pub symbol: String,
    pub first_day: Date,
    pub new_shares: i32,
    pub old_shares: i32,
    pub kind: Option<String>,
    pub event: Option<String>,
    pub source: String,
    pub note: String,
    pub entered_by_username: Option<String>,
    pub entered_at: OffsetDateTime,
    pub confirmed_by_username: Option<String>,
    pub confirmed_at: Option<OffsetDateTime>,
}

pub struct NewSplit<'a> {
    pub symbol: &'a str,
    pub first_day: Date,
    pub new_shares: i32,
    pub old_shares: i32,
    pub kind: Option<SplitKind>,
    pub event: Option<SplitEvent>,
    pub source: &'a str,
    pub note: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct Seen {
    pub first_day: Date,
    pub new_shares: i32,
    pub old_shares: i32,
    pub kind: SplitKind,
    pub event: Option<SplitEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct EnteredSplit {
    pub id: i64,
    pub symbol: String,
    pub first_day: Date,
    pub lots_day: Option<Date>,
    pub new_shares: i32,
    pub old_shares: i32,
    pub kind: Option<String>,
    pub event: Option<String>,
    pub is_confirmed: bool,
    pub is_removed: bool,
}

pub async fn entered(pool: &PgPool) -> sqlx::Result<Vec<EnteredSplit>> {
    sqlx::query_as(
        "select id, symbol, first_day, lots_day, new_shares, old_shares, kind, event, \
         confirmed_at is not null as is_confirmed, removed_at is not null as is_removed \
         from stock_splits order by first_day desc, symbol, id",
    )
    .fetch_all(pool)
    .await
}

const SELECT: &str = "select s.id, s.symbol, s.first_day, s.new_shares, s.old_shares, s.kind, \
    s.event, s.source, s.note, e.username as entered_by_username, s.entered_at, \
    c.username as confirmed_by_username, s.confirmed_at from stock_splits s \
    left join users e on e.id = s.entered_by left join users c on c.id = s.confirmed_by \
    where s.removed_at is null";

pub async fn list(pool: &PgPool) -> sqlx::Result<Vec<SplitRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} order by s.confirmed_at is not null, s.first_day desc, s.symbol"
    )))
    .fetch_all(pool)
    .await
}

pub async fn one(connection: &mut PgConnection, id: i64) -> sqlx::Result<Option<SplitRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} and s.id = $1")))
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub async fn is_listed(connection: &mut PgConnection, symbol: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from lot_sizes where underlying = $1 and instrument_kind in \
         ('stock_future', 'stock_option', 'equity')) or exists (select 1 from lot_days \
         where underlying = $1 and instrument_kind in ('stock_future', 'stock_option', 'equity'))",
    )
    .bind(symbol)
    .fetch_one(connection)
    .await
}

pub async fn insert(
    connection: &mut PgConnection,
    split: &NewSplit<'_>,
    (entered_by, lots_day): (Option<Uuid>, Option<Date>),
    now: OffsetDateTime,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into stock_splits (symbol, first_day, new_shares, old_shares, kind, source, note, \
         entered_by, entered_at, lots_day, event) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) returning id",
    )
    .bind(split.symbol)
    .bind(split.first_day)
    .bind(split.new_shares)
    .bind(split.old_shares)
    .bind(split.kind.map(SplitKind::name))
    .bind(split.source)
    .bind(split.note)
    .bind(entered_by)
    .bind(now)
    .bind(lots_day)
    .bind(split.event.map(SplitEvent::name))
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn change(
    connection: &mut PgConnection,
    id: i64,
    split: &NewSplit<'_>,
) -> Result<bool, RowError> {
    let changed = sqlx::query(
        "update stock_splits set symbol = $2, first_day = $3, new_shares = $4, old_shares = $5, \
         kind = $6, source = $7, note = $8, event = $9 \
         where id = $1 and confirmed_at is null and removed_at is null",
    )
    .bind(id)
    .bind(split.symbol)
    .bind(split.first_day)
    .bind(split.new_shares)
    .bind(split.old_shares)
    .bind(split.kind.map(SplitKind::name))
    .bind(split.source)
    .bind(split.note)
    .bind(split.event.map(SplitEvent::name))
    .execute(connection)
    .await
    .map_err(taken)?;
    Ok(changed.rows_affected() == 1)
}

pub async fn confirm(
    connection: &mut PgConnection,
    id: i64,
    seen: Seen,
    (confirmed_by, now): (Uuid, OffsetDateTime),
) -> sqlx::Result<bool> {
    let confirmed = sqlx::query(
        "update stock_splits set confirmed_by = $2, confirmed_at = $3, kind = $4 \
         where id = $1 and first_day = $5 and new_shares = $6 and old_shares = $7 \
         and coalesce(kind, $4) = $4 and event is not distinct from $8 \
         and confirmed_at is null and removed_at is null",
    )
    .bind(id)
    .bind(confirmed_by)
    .bind(now)
    .bind(seen.kind.name())
    .bind(seen.first_day)
    .bind(seen.new_shares)
    .bind(seen.old_shares)
    .bind(seen.event.map(SplitEvent::name))
    .execute(connection)
    .await?;
    Ok(confirmed.rows_affected() == 1)
}

pub async fn remove(
    connection: &mut PgConnection,
    id: i64,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let removed = sqlx::query(
        "update stock_splits set removed_at = $2, confirmed_by = null, confirmed_at = null \
         where id = $1 and removed_at is null",
    )
    .bind(id)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(removed.rows_affected() == 1)
}

use crate::db::key_page::KeyPage;
use crate::db::page::{Cursor, Page, PageRequest};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use ssp_core::tables::InstrumentKind;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub const NO_EXPIRY: &str = "-";

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct DayLot {
    pub underlying: String,
    pub instrument_kind: String,
    pub expiry: Option<Date>,
    pub nse: Option<i32>,
    pub dhan: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct After {
    pub underlying: String,
    pub kind: InstrumentKind,
    pub expiry: Option<Date>,
}

#[derive(Debug, Clone, Copy)]
pub struct DayFilter<'a> {
    pub day: Date,
    pub underlying: Option<&'a str>,
    pub disagreeing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct FileRead {
    pub source: String,
    pub day: Date,
    pub file_name: String,
    pub file_sha256: Option<String>,
    pub read_at: OffsetDateTime,
    pub lots: i32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct Download {
    pub id: Uuid,
    pub target: Json<Value>,
    pub status: String,
    pub error: Option<String>,
    pub progress: Option<Json<Value>>,
    pub created_at: OffsetDateTime,
    pub started_at: Option<OffsetDateTime>,
    pub finished_at: Option<OffsetDateTime>,
}

impl DayLot {
    pub fn key(&self) -> String {
        let expiry = self
            .expiry
            .map_or(NO_EXPIRY.to_string(), |expiry| expiry.to_string());
        format!("{}|{}|{expiry}", self.underlying, self.instrument_kind)
    }
}

const DAY_LOTS: &str = "with day as (select underlying, instrument_kind, expiry, \
    max(lot_size) filter (where source = 'nse') as nse, \
    max(lot_size) filter (where source = 'dhan') as dhan from lot_days \
    where day = $1 and ($2::text is null or underlying = $2) \
    group by underlying, instrument_kind, expiry) \
    select underlying, instrument_kind, expiry, nse, dhan from day \
    where (not $3 or nse <> dhan)";

const ORDERED: &str = "(underlying, instrument_kind, coalesce(expiry, '-infinity'::date))";

pub async fn day_lots(
    pool: &PgPool,
    filter: DayFilter<'_>,
    after: Option<&After>,
    page: &KeyPage,
) -> sqlx::Result<Page<DayLot>> {
    let rows: Vec<DayLot> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{DAY_LOTS} and ($4::text is null or {ORDERED} > ($4, $5, coalesce($6, '-infinity'::date))) \
         order by {ORDERED} limit $7"
    )))
    .bind(filter.day)
    .bind(filter.underlying)
    .bind(filter.disagreeing)
    .bind(after.map(|after| after.underlying.as_str()))
    .bind(after.map(|after| after.kind.name()))
    .bind(after.and_then(|after| after.expiry))
    .bind(page.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select count(*) from ({DAY_LOTS}) as counted"
    )))
    .bind(filter.day)
    .bind(filter.underlying)
    .bind(filter.disagreeing)
    .fetch_one(pool)
    .await?;
    Ok(page.finish(rows, total, DayLot::key))
}

pub async fn files(pool: &PgPool) -> sqlx::Result<Vec<FileRead>> {
    sqlx::query_as(
        "select source, day, file_name, file_sha256, read_at, lots, error from lot_files \
         order by day, source",
    )
    .fetch_all(pool)
    .await
}

pub async fn disagreeing_days(pool: &PgPool) -> sqlx::Result<Vec<(Date, i64)>> {
    sqlx::query_as(
        "select n.day, count(*) from lot_days n join lot_days d on d.day = n.day \
         and d.source = 'dhan' and d.underlying = n.underlying \
         and d.instrument_kind = n.instrument_kind and d.expiry is not distinct from n.expiry \
         where n.source = 'nse' and n.lot_size <> d.lot_size group by n.day order by n.day",
    )
    .fetch_all(pool)
    .await
}

pub async fn downloads(pool: &PgPool, request: &PageRequest) -> sqlx::Result<Page<Download>> {
    let (at, id) = request.cursor.map(|cursor| (cursor.at, cursor.id)).unzip();
    let rows: Vec<Download> = sqlx::query_as(
        "select id, target, status, error, progress, created_at, started_at, finished_at \
         from jobs where kind = 'lot_refresh' \
         and ($1::timestamptz is null or (created_at, id) < ($1, $2)) \
         order by created_at desc, id desc limit $3",
    )
    .bind(at)
    .bind(id)
    .bind(request.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total = sqlx::query_scalar("select count(*) from jobs where kind = 'lot_refresh'")
        .fetch_one(pool)
        .await?;
    Ok(Page::from_rows(rows, request, total, |row: &Download| {
        Cursor {
            at: row.created_at,
            id: row.id,
        }
    }))
}

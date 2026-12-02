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
    pub nse_day: Option<Date>,
    pub dhan: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct After {
    pub underlying: String,
    pub kind: InstrumentKind,
    pub expiry: Option<Date>,
}

#[derive(Debug, Clone)]
pub struct DayFilter<'a> {
    pub day: Date,
    pub underlying: Option<&'a str>,
    pub disagreeing: bool,
    pub held: Option<Vec<String>>,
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

const SAME: &str = "n.underlying = l.underlying and n.instrument_kind = l.instrument_kind \
    and n.expiry is not distinct from l.expiry";

const DAY_LOTS: &str = "with listed as (select distinct underlying, instrument_kind, expiry \
    from lot_days where day = $1 and ($2::text is null or underlying = $2) \
    and ($4::text[] is null or underlying = any($4))), \
    compared as (select l.underlying, l.instrument_kind, l.expiry, n.lot_size as nse, \
    n.day as nse_day, d.lot_size as dhan from listed l \
    left join lateral (select n.lot_size, n.day from lot_days n where n.source = 'nse' \
    and {SAME} and n.day <= $1 order by n.day desc limit 1) n on true \
    left join lot_days d on d.day = $1 and d.source = 'dhan' and d.underlying = l.underlying \
    and d.instrument_kind = l.instrument_kind and d.expiry is not distinct from l.expiry) \
    select underlying, instrument_kind, expiry, nse, nse_day, dhan from compared \
    where (not $3 or nse <> dhan)";

fn day_lots_sql() -> String {
    DAY_LOTS.replace("{SAME}", SAME)
}

const ORDERED: &str = "(underlying, instrument_kind, coalesce(expiry, '-infinity'::date))";

pub async fn day_lots(
    pool: &PgPool,
    filter: DayFilter<'_>,
    after: Option<&After>,
    page: &KeyPage,
) -> sqlx::Result<Page<DayLot>> {
    let base = day_lots_sql();
    let rows: Vec<DayLot> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{base} and ($5::text is null or {ORDERED} > ($5, $6, coalesce($7, '-infinity'::date))) \
         order by {ORDERED} limit $8"
    )))
    .bind(filter.day)
    .bind(filter.underlying)
    .bind(filter.disagreeing)
    .bind(&filter.held)
    .bind(after.map(|after| after.underlying.as_str()))
    .bind(after.map(|after| after.kind.name()))
    .bind(after.and_then(|after| after.expiry))
    .bind(page.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select count(*) from ({base}) as counted"
    )))
    .bind(filter.day)
    .bind(filter.underlying)
    .bind(filter.disagreeing)
    .bind(&filter.held)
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

pub async fn disagreeing_days(
    pool: &PgPool,
    held: Option<&[String]>,
) -> sqlx::Result<Vec<(Date, i64)>> {
    sqlx::query_as(
        "select d.day, count(*) from lot_days d join lateral (select n.lot_size from lot_days n \
         where n.source = 'nse' and n.underlying = d.underlying \
         and n.instrument_kind = d.instrument_kind and n.expiry is not distinct from d.expiry \
         and n.day <= d.day order by n.day desc limit 1) n on true \
         where d.source = 'dhan' and ($1::text[] is null or d.underlying = any($1)) \
         and n.lot_size <> d.lot_size group by d.day order by d.day",
    )
    .bind(held)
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

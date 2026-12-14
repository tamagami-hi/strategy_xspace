use crate::jobs::lot_master::{Contract, Master};
use crate::jobs::lot_plan::Change;
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, PgPool};
use ssp_core::tables::{InstrumentKind, LotSizeRow};
use std::collections::{BTreeMap, BTreeSet};
use time::{Date, OffsetDateTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LotSource {
    Nse,
    Dhan,
}

impl LotSource {
    pub fn name(self) -> &'static str {
        match self {
            Self::Nse => "nse",
            Self::Dhan => "dhan",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotRow {
    pub underlying: String,
    pub kind: InstrumentKind,
    pub expiry: Option<Date>,
    pub lot: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct LotFile<'a> {
    pub source: LotSource,
    pub day: Date,
    pub name: &'a str,
    pub sha256: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Disagreement {
    pub underlying: String,
    pub instrument_kind: String,
    pub expiry: Option<Date>,
    pub nse: i32,
    pub nse_day: Date,
    pub dhan: i32,
    pub dhan_day: Date,
}

impl Disagreement {
    pub fn view(&self) -> Value {
        json!({
            "underlying": self.underlying,
            "instrument_kind": self.instrument_kind,
            "expiry_date": self.expiry.map(|expiry| expiry.to_string()),
            "nse_lot": self.nse,
            "nse_date": self.nse_day.to_string(),
            "dhan_lot": self.dhan,
            "dhan_date": self.dhan_day.to_string(),
        })
    }
}

type Key = (InstrumentKind, String, Date);

pub struct Standing {
    pub master: Master,
    pub day: Date,
    sources: BTreeMap<Key, String>,
}

#[derive(FromRow)]
struct Stood {
    underlying: String,
    instrument_kind: String,
    expiry: Option<Date>,
    lot_size: i32,
    source: String,
    file_name: String,
    day: Date,
}

impl Stood {
    fn named(&self) -> String {
        format!("{} {} {}", self.source, self.file_name, self.day)
    }
}

impl Standing {
    pub fn source_of(&self, change: &Change, rows: &[LotSizeRow]) -> String {
        let key = match change {
            Change::Add {
                underlying,
                kind,
                first_expiry,
                ..
            } => Some((*kind, underlying.clone(), *first_expiry)),
            Change::Correct { id, .. } => rows.iter().find(|row| row.id == *id).map(|row| {
                (
                    row.instrument_kind,
                    row.underlying.clone(),
                    row.first_expiry,
                )
            }),
        };
        key.and_then(|key| self.sources.get(&key).cloned())
            .unwrap_or_else(|| format!("the day lots to {}", self.day))
    }
}

async fn upsert_file(
    connection: &mut PgConnection,
    file: &LotFile<'_>,
    lots: usize,
    error: Option<&str>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into lot_files (source, day, file_name, file_sha256, read_at, lots, error) \
         values ($1, $2, $3, $4, $5, $6, $7) on conflict (source, day) do update set \
         file_name = excluded.file_name, file_sha256 = excluded.file_sha256, \
         read_at = excluded.read_at, lots = excluded.lots, error = excluded.error",
    )
    .bind(file.source.name())
    .bind(file.day)
    .bind(file.name)
    .bind(file.sha256)
    .bind(now)
    .bind(i32::try_from(lots).unwrap_or(i32::MAX))
    .bind(error)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn record(
    connection: &mut PgConnection,
    file: &LotFile<'_>,
    rows: &[LotRow],
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    upsert_file(connection, file, rows.len(), None, now).await?;
    sqlx::query("delete from lot_days where day = $1 and source = $2")
        .bind(file.day)
        .bind(file.source.name())
        .execute(&mut *connection)
        .await?;
    insert_missing(connection, file, rows).await?;
    Ok(())
}

pub async fn add_missing(
    connection: &mut PgConnection,
    file: &LotFile<'_>,
    rows: &[LotRow],
) -> sqlx::Result<u64> {
    let added = insert_missing(connection, file, rows).await?;
    if added > 0 {
        sqlx::query("update lot_files set lots = lots + $3 where source = $1 and day = $2")
            .bind(file.source.name())
            .bind(file.day)
            .bind(i32::try_from(added).unwrap_or(i32::MAX))
            .execute(connection)
            .await?;
    }
    Ok(added)
}

async fn insert_missing(
    connection: &mut PgConnection,
    file: &LotFile<'_>,
    rows: &[LotRow],
) -> sqlx::Result<u64> {
    let underlyings: Vec<&str> = rows.iter().map(|row| row.underlying.as_str()).collect();
    let kinds: Vec<&str> = rows.iter().map(|row| row.kind.name()).collect();
    let expiries: Vec<Option<Date>> = rows.iter().map(|row| row.expiry).collect();
    let lots: Vec<i32> = rows.iter().map(|row| row.lot).collect();
    let inserted = sqlx::query(
        "insert into lot_days (day, source, underlying, instrument_kind, expiry, lot_size, \
         file_name, file_sha256) select $1, $2, rows.underlying, rows.kind, rows.expiry, \
         rows.lot, $3, $4 from unnest($5::text[], $6::text[], $7::date[], $8::int4[]) \
         as rows (underlying, kind, expiry, lot) on conflict do nothing",
    )
    .bind(file.day)
    .bind(file.source.name())
    .bind(file.name)
    .bind(file.sha256.unwrap_or_default())
    .bind(underlyings)
    .bind(kinds)
    .bind(expiries)
    .bind(lots)
    .execute(connection)
    .await?;
    Ok(inserted.rows_affected())
}

pub async fn refuse(
    connection: &mut PgConnection,
    file: &LotFile<'_>,
    error: &str,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    upsert_file(connection, file, 0, Some(error), now).await
}

pub async fn days_read(
    pool: &PgPool,
    source: LotSource,
) -> sqlx::Result<BTreeMap<Date, Option<String>>> {
    let days: Vec<(Date, Option<String>)> =
        sqlx::query_as("select day, file_sha256 from lot_files where source = $1")
            .bind(source.name())
            .fetch_all(pool)
            .await?;
    Ok(days.into_iter().collect())
}

pub async fn days_kept(pool: &PgPool, source: LotSource) -> sqlx::Result<BTreeMap<Date, String>> {
    let days: Vec<(Date, String)> = sqlx::query_as(
        "select day, file_sha256 from lot_files where source = $1 and error is null \
         and file_sha256 is not null",
    )
    .bind(source.name())
    .fetch_all(pool)
    .await?;
    Ok(days.into_iter().collect())
}

const NEWEST: &str = "with newest as (select distinct on (source, underlying, instrument_kind, \
    expiry) source, underlying, instrument_kind, expiry, lot_size, day from lot_days \
    where underlying = any($3) order by source, underlying, instrument_kind, expiry, day desc) \
    select n.underlying, n.instrument_kind, n.expiry, n.lot_size as nse, n.day as nse_day, \
    d.lot_size as dhan, d.day as dhan_day from newest n join newest d on d.source = 'dhan' \
    and d.underlying = n.underlying and d.instrument_kind = n.instrument_kind \
    and d.expiry is not distinct from n.expiry \
    where n.source = 'nse' and n.lot_size <> d.lot_size and exists (select 1 from lot_days r \
    where r.day = $1 and r.source = $2 and r.underlying = n.underlying \
    and r.instrument_kind = n.instrument_kind and r.expiry is not distinct from n.expiry) \
    order by n.underlying, n.instrument_kind, n.expiry";

pub async fn disagreements(
    connection: &mut PgConnection,
    file: &LotFile<'_>,
    held: &BTreeSet<String>,
) -> sqlx::Result<Vec<Disagreement>> {
    let held: Vec<&str> = held.iter().map(String::as_str).collect();
    sqlx::query_as(NEWEST)
        .bind(file.day)
        .bind(file.source.name())
        .bind(held)
        .fetch_all(connection)
        .await
}

const STANDING: &str = "select distinct on (underlying, instrument_kind, expiry) \
    underlying, instrument_kind, expiry, lot_size, source, file_name, day from lot_days \
    where expiry is not null and underlying = any($1) \
    order by underlying, instrument_kind, expiry, day desc, source = 'dhan' desc";

const EQUITIES: &str = "select underlying, instrument_kind, expiry, lot_size, source, \
    file_name, day from lot_days where instrument_kind = 'equity' and underlying = any($1) \
    and day = (select max(day) from lot_days where instrument_kind = 'equity')";

pub async fn standing(
    connection: &mut PgConnection,
    held: &BTreeSet<String>,
) -> sqlx::Result<Option<Standing>> {
    let held: Vec<&str> = held.iter().map(String::as_str).collect();
    let contracts: Vec<Stood> = sqlx::query_as(STANDING)
        .bind(&held)
        .fetch_all(&mut *connection)
        .await?;
    let equities: Vec<Stood> = sqlx::query_as(EQUITIES)
        .bind(&held)
        .fetch_all(&mut *connection)
        .await?;
    let newest = contracts.iter().chain(&equities).map(|row| row.day).max();
    let Some(newest) = newest else {
        return Ok(None);
    };
    let day = equities.first().map_or(newest, |row| row.day);
    let mut standing = Standing {
        master: Master::default(),
        day,
        sources: BTreeMap::new(),
    };
    for row in &contracts {
        let (Some(kind), Some(expiry)) =
            (InstrumentKind::from_name(&row.instrument_kind), row.expiry)
        else {
            continue;
        };
        let contract = Contract {
            kind,
            underlying: row.underlying.clone(),
            expiry,
        };
        standing.master.contracts.insert(contract, row.lot_size);
        let key = (kind, row.underlying.clone(), expiry);
        standing.sources.insert(key, row.named());
    }
    for row in &equities {
        standing
            .master
            .equities
            .insert(row.underlying.clone(), row.lot_size);
        let key = (InstrumentKind::Equity, row.underlying.clone(), day);
        standing.sources.insert(key, row.named());
    }
    Ok(Some(standing))
}

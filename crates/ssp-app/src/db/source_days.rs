use sqlx::types::Json;
use sqlx::{PgExecutor, PgPool};
use ssp_core::backtest::RefusedCandle as RefusedFile;
use ssp_core::scan::candles::equity_source;
use ssp_core::scan::{Holding, ScanIndex, ScanKind, ScanRecord, ScanState};
use std::collections::BTreeSet;
use time::{Date, OffsetDateTime};

#[derive(Debug, thiserror::Error)]
pub enum SourceDaysError {
    #[error("source_days names {value:?}, which is no {what}")]
    Unknown { what: &'static str, value: String },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    pub kind: ScanKind,
    pub state: ScanState,
    pub days: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedCandle {
    pub date: Date,
    pub source: String,
    pub reason: String,
    pub scanned_at: OffsetDateTime,
}

pub async fn put(
    executor: impl PgExecutor<'_>,
    record: &ScanRecord,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let holdings = record.holdings.as_ref().map(Json);
    let count = |value: Option<u64>| value.and_then(|value| i64::try_from(value).ok());
    sqlx::query(
        "insert into source_days (date, source, kind, state, reason, schema_version, frames, \
         refused_frames, duplicates, axis_untrusted, scanned_at, holdings) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
         on conflict (date, source) do update set kind = excluded.kind, state = excluded.state, \
         reason = excluded.reason, schema_version = excluded.schema_version, \
         frames = excluded.frames, refused_frames = excluded.refused_frames, \
         duplicates = excluded.duplicates, axis_untrusted = excluded.axis_untrusted, \
         scanned_at = excluded.scanned_at, holdings = excluded.holdings",
    )
    .bind(record.date)
    .bind(&record.source)
    .bind(record.kind.name())
    .bind(record.state.name())
    .bind(&record.reason)
    .bind(
        record
            .schema_version
            .and_then(|version| i32::try_from(version).ok()),
    )
    .bind(count(record.frames))
    .bind(count(record.refused_frames))
    .bind(count(record.duplicates))
    .bind(record.axis_untrusted)
    .bind(now)
    .bind(holdings)
    .execute(executor)
    .await?;
    Ok(())
}

fn kind_and_state(kind: String, state: String) -> Result<(ScanKind, ScanState), SourceDaysError> {
    let unknown = |what, value| SourceDaysError::Unknown { what, value };
    let found_kind = ScanKind::from_name(&kind).ok_or_else(|| unknown("scan kind", kind))?;
    let found_state = ScanState::from_name(&state).ok_or_else(|| unknown("scan state", state))?;
    Ok((found_kind, found_state))
}

pub async fn index(pool: &PgPool) -> Result<ScanIndex, SourceDaysError> {
    let rows: Vec<(Date, String, String, String)> = sqlx::query_as(
        "select date, source, kind, state from source_days \
         where kind in ('archive_chain', 'archive_matrix') order by date, source",
    )
    .fetch_all(pool)
    .await?;
    let mut index = ScanIndex::default();
    for (date, source, kind, state) in rows {
        let (kind, state) = kind_and_state(kind, state)?;
        index.insert(&ScanRecord::unread(date, source, kind, state));
    }
    Ok(index)
}

pub async fn counts(pool: &PgPool) -> Result<Vec<Count>, SourceDaysError> {
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "select kind, state, count(*) from source_days group by kind, state order by kind, state",
    )
    .fetch_all(pool)
    .await?;
    let mut counts = Vec::with_capacity(rows.len());
    for (kind, state, days) in rows {
        let (kind, state) = kind_and_state(kind, state)?;
        counts.push(Count { kind, state, days });
    }
    Ok(counts)
}

pub async fn equity_stocks(
    pool: &PgPool,
    from: Date,
    to: Date,
) -> Result<BTreeSet<String>, sqlx::Error> {
    let rows: Vec<(Json<Vec<Holding>>,)> = sqlx::query_as(
        "select holdings from source_days where kind = 'candle' and state = 'accepted' \
         and source = $1 and date between $2 and $3 and holdings is not null",
    )
    .bind(equity_source())
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await?;
    let held = rows.into_iter().flat_map(|(Json(holdings),)| holdings);
    Ok(held.map(|holding| holding.key.name().to_string()).collect())
}

pub async fn candle_dates(pool: &PgPool, source: &str) -> Result<BTreeSet<Date>, sqlx::Error> {
    let rows: Vec<(Date,)> = sqlx::query_as(
        "select date from source_days where kind = 'candle' and state = 'accepted' \
         and source = $1",
    )
    .bind(source)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(date,)| date).collect())
}

pub async fn refused_candles(pool: &PgPool) -> Result<Vec<RefusedCandle>, sqlx::Error> {
    let rows: Vec<(Date, String, String, OffsetDateTime)> = sqlx::query_as(
        "select date, source, reason, scanned_at from source_days \
         where kind = 'candle' and state = 'refused' order by date, source",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(date, source, reason, scanned_at)| RefusedCandle {
            date,
            source,
            reason,
            scanned_at,
        })
        .collect())
}

pub async fn delete(
    executor: impl PgExecutor<'_>,
    date: Date,
    source: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("delete from source_days where date = $1 and source = $2")
        .bind(date)
        .bind(source)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn reason(
    pool: &PgPool,
    date: Date,
    source: &str,
) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("select reason from source_days where date = $1 and source = $2")
            .bind(date)
            .bind(source)
            .fetch_optional(pool)
            .await?;
    Ok(row.and_then(|(reason,)| reason))
}

pub async fn put_refused_candles(
    pool: &PgPool,
    refused: &[RefusedFile],
) -> Result<(), sqlx::Error> {
    let now = OffsetDateTime::now_utc();
    for file in refused {
        let (date, source) = (file.date, file.source.clone());
        let (kind, state) = (ScanKind::Candle, ScanState::Refused);
        let record = ScanRecord::not_accepted(date, source, kind, state, file.error.clone());
        put(pool, &record, now).await?;
    }
    Ok(())
}

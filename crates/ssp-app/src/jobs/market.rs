use crate::db::tables;
use crate::jobs::queue::{self, Kind};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use ssp_core::archive::layout::{Underlying, list_chain_days, parse_date};
use ssp_core::registry::market::{MarketRow, market_file, write_market_days};
use ssp_core::registry::minutes::{
    MinuteRow, dates_held, minutes_file, read_minutes, session_minutes,
};
use ssp_core::registry::register::{SourceDay, source_of};
use ssp_core::registry::table::Registry;
use ssp_core::results::table::read_table;
use ssp_core::tables::{RiskFreeRateRow, SessionRow};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use time::{Date, OffsetDateTime};

pub const MARKET_DAYS: &str = "market_days";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub from: Date,
    pub to: Option<Date>,
}

impl Span {
    fn holds(&self, date: Date) -> bool {
        date >= self.from && self.to.is_none_or(|to| date <= to)
    }
}

#[derive(Debug, Clone)]
pub struct MarketInputs {
    pub data: PathBuf,
    pub sessions: Vec<SessionRow>,
    pub rates: Vec<RiskFreeRateRow>,
    pub again: Option<Span>,
}

#[derive(Debug, Deserialize)]
struct Asked {
    from: String,
    to: Option<String>,
}

pub fn target(span: Span) -> Value {
    let to = span.to.map(|to| to.to_string());
    json!({ MARKET_DAYS: { "from": span.from.to_string(), "to": to } })
}

pub async fn write_again(
    connection: &mut PgConnection,
    span: Span,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    queue::enqueue(connection, None, Kind::RegistryCheck, &target(span), now).await?;
    Ok(())
}

pub fn span_of(target: &Value) -> Result<Option<Span>, String> {
    let Some(asked) = target.get(MARKET_DAYS) else {
        return Ok(None);
    };
    let asked = Asked::deserialize(asked)
        .map_err(|error| format!("{MARKET_DAYS} is not a range of dates: {error}"))?;
    let date =
        |text: &str| parse_date(text).ok_or_else(|| format!("{MARKET_DAYS}: {text} is not a date"));
    Ok(Some(Span {
        from: date(&asked.from)?,
        to: asked.to.as_deref().map(date).transpose()?,
    }))
}

pub async fn inputs(pool: &PgPool, data: &Path, target: &Value) -> Result<MarketInputs, String> {
    let again = span_of(target)?;
    let unread = |error: tables::TablesError| format!("the admin rows were not read: {error}");
    Ok(MarketInputs {
        data: data.to_path_buf(),
        sessions: tables::sessions(pool).await.map_err(unread)?,
        rates: tables::risk_free_rates(pool).await.map_err(unread)?,
        again,
    })
}

fn registered_days(archive: &Path, registry: &Registry) -> Result<Vec<SourceDay>, String> {
    let listing = list_chain_days(archive, None)
        .map_err(|error| format!("could not list {}: {error}", archive.display()))?;
    Ok(listing
        .days
        .iter()
        .filter(|day| registry.is_registered(day.date, &source_of(day.underlying)))
        .map(|day| SourceDay {
            underlying: day.underlying,
            date: day.date,
        })
        .collect())
}

pub fn days_again(
    archive: &Path,
    registry: &Registry,
    span: Span,
    registered: &[SourceDay],
) -> Result<Vec<SourceDay>, String> {
    Ok(registered_days(archive, registry)?
        .into_iter()
        .filter(|day| span.holds(day.date))
        .filter(|day| !registered.contains(day))
        .collect())
}

struct Written {
    daily: BTreeSet<Date>,
    minutes: BTreeSet<Date>,
}

fn dates_in<E: std::fmt::Display>(
    file: &Path,
    read: impl FnOnce(&Path) -> Result<BTreeSet<Date>, E>,
) -> Result<BTreeSet<Date>, String> {
    if !file.exists() {
        return Ok(BTreeSet::new());
    }
    read(file).map_err(|error| format!("{} was not read: {error}", file.display()))
}

fn dates_written(data: &Path, underlying: Underlying) -> Result<Written, String> {
    let daily = dates_in(&market_file(data, underlying), |file| {
        read_table::<MarketRow>(file).map(|rows| rows.into_iter().map(|row| row.date).collect())
    })?;
    let minutes = dates_in(&minutes_file(data, underlying), dates_held)?;
    Ok(Written { daily, minutes })
}

pub fn days_without_a_row(
    archive: &Path,
    registry: &Registry,
    inputs: &MarketInputs,
    listed: &[SourceDay],
) -> Result<Vec<SourceDay>, String> {
    let mut written: BTreeMap<Underlying, Written> = BTreeMap::new();
    let mut lacking = Vec::new();
    for day in registered_days(archive, registry)? {
        if listed.contains(&day) {
            continue;
        }
        let held = match written.entry(day.underlying) {
            Entry::Occupied(held) => held.into_mut(),
            Entry::Vacant(empty) => empty.insert(dates_written(&inputs.data, day.underlying)?),
        };
        let has_minutes =
            session_minutes(&inputs.sessions, day.underlying.name(), day.date).is_some();
        if !held.daily.contains(&day.date) || has_minutes && !held.minutes.contains(&day.date) {
            lacking.push(day);
        }
    }
    Ok(lacking)
}

pub fn minute_rows(data: &Path, underlying: Underlying) -> Vec<MinuteRow> {
    let path = minutes_file(data, underlying);
    if !path.exists() {
        return Vec::new();
    }
    read_minutes(&path).unwrap_or_else(|error| {
        tracing::warn!("market: {} not read: {error}", path.display());
        Vec::new()
    })
}

pub fn market_rows(data: &Path, underlying: Underlying) -> Vec<MarketRow> {
    let path = market_file(data, underlying);
    if !path.exists() {
        return Vec::new();
    }
    match read_table::<MarketRow>(&path) {
        Ok(mut rows) => {
            rows.sort_by_key(|row| row.date);
            rows
        }
        Err(error) => {
            tracing::warn!("market: {} not read: {error}", path.display());
            Vec::new()
        }
    }
}

pub fn write(
    archive: &Path,
    inputs: &MarketInputs,
    days: &[SourceDay],
    stop: &AtomicBool,
) -> Value {
    let (mut rows, mut minute_rows) = (0, 0);
    let mut refused = Vec::new();
    for day in days {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let one = std::slice::from_ref(day);
        match write_market_days(archive, &inputs.data, one, &inputs.sessions, &inputs.rates) {
            Ok(written) => {
                rows += written.rows;
                minute_rows += written.minute_rows;
            }
            Err(error) => {
                tracing::warn!("registry_check: no market row written: {error}");
                refused.push(json!({
                    "underlying": day.underlying.name(),
                    "date": day.date.to_string(),
                    "error": error.to_string(),
                }));
            }
        }
    }
    json!({ "rows": rows, "minute_rows": minute_rows, "refused": refused })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/market.rs"]
mod tests;

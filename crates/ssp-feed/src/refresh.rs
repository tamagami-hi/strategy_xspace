use crate::config::FeedConfig;
use crate::db::{source_days, tables};
use crate::feed_of;
use crate::http::{FeedState, Tables};
use crate::minute_sources::refresh_minutes;
use crate::routes_indices::list_indices;
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use ssp_core::archive::layout::INDICES;
use ssp_core::calendar::days::{IndexDay, index_days};
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::catalogue::object::Catalogue;
use ssp_core::feed::FeedError;
use std::path::Path;
use std::sync::{Arc, PoisonError};
use std::time::Duration;
use time::OffsetDateTime;

pub const REFRESH: Duration = Duration::from_secs(60);
const CONNECTIONS: u32 = 2;

#[derive(Debug, Clone, Default)]
pub struct Listing {
    pub days: Vec<IndexDay>,
    pub built_ts: u64,
}

pub fn listing_of(archive: &Path, now_ms: u64) -> anyhow::Result<Listing> {
    let days = if archive.join(INDICES).is_dir() {
        index_days(archive)?
    } else {
        Vec::new()
    };
    Ok(Listing {
        days,
        built_ts: now_ms,
    })
}

pub async fn tables_of(pool: &PgPool, previous: &Tables) -> anyhow::Result<Tables> {
    let mark = source_days::mark(pool).await?;
    let scanned = match previous.scan_mark {
        Some(read) if read == mark => Arc::clone(&previous.scanned),
        _ => Arc::new(source_days::scanned(pool).await?),
    };
    Ok(Tables {
        rates: tables::risk_free_rates(pool).await?,
        sessions: tables::sessions(pool).await?,
        lot_sizes: tables::lot_sizes(pool).await?,
        charges: tables::charges(pool).await?,
        scanned,
        scan_mark: Some(mark),
    })
}

async fn reload(
    state: &FeedState,
    config: &FeedConfig,
    pool: Option<&PgPool>,
) -> anyhow::Result<()> {
    let copy = config.clone();
    let (feed, listing) = tokio::task::spawn_blocking(move || {
        let now_ms = OffsetDateTime::now_utc().unix_timestamp().max(0) as u64 * 1000;
        let listing = copy
            .archive
            .as_deref()
            .map(|archive| listing_of(archive, now_ms))
            .transpose()?;
        anyhow::Ok((feed_of(&copy)?, listing))
    })
    .await??;
    *state.feed.write().unwrap_or_else(PoisonError::into_inner) = feed;
    *state
        .listing
        .write()
        .unwrap_or_else(PoisonError::into_inner) = listing.map(Arc::new);
    if let Some(pool) = pool {
        let read = tables_of(pool, &state.tables()).await?;
        *state.tables.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(read);
    }
    relist_candles(state, pool).await
}

async fn relist_candles(state: &FeedState, pool: Option<&PgPool>) -> anyhow::Result<()> {
    if state.candles.is_none() {
        return Ok(());
    }
    state.lists.stocks.fill(pool.cloned());
    let mark = state.tables().scan_mark;
    if state.lists.indices().is_some() && state.lists.listed_at() == mark {
        return Ok(());
    }
    let listing = state.clone();
    tokio::task::spawn_blocking(move || list_indices(&listing)).await?;
    if let Some(pool) = pool {
        refresh_minutes(state, pool).await?;
    }
    state.lists.set_listed_at(mark);
    Ok(())
}

pub fn pool_of(config: &FeedConfig) -> Option<PgPool> {
    config.database_url.as_deref().and_then(|url| {
        PgPoolOptions::new()
            .max_connections(CONNECTIONS)
            .connect_lazy(url)
            .inspect_err(|error| tracing::warn!(%error, "the feed's database URL is refused"))
            .ok()
    })
}

pub async fn keep_fresh(state: FeedState, config: FeedConfig) {
    loop {
        if let Err(error) = reload(&state, &config, state.pool.as_ref()).await {
            tracing::warn!(%error, "the feed's sources were not reloaded");
        }
        tokio::time::sleep(REFRESH).await;
    }
}

pub fn catalogue_object(listing: &Listing, tables: &Tables, query: &Query) -> Catalogue {
    let inputs = Inputs {
        days: &listing.days,
        scans: &tables.scanned.index,
        matrix: &tables.scanned.matrix,
        lot_sizes: &tables.lot_sizes,
        charges: &tables.charges,
        sessions: &tables.sessions,
    };
    build_catalogue(&inputs, query, listing.built_ts)
}

pub fn catalogue(listing: &Listing, tables: &Tables, query: &Query) -> Result<Value, FeedError> {
    let built = catalogue_object(listing, tables, query);
    serde_json::to_value(built).map_err(|error| FeedError::Internal(error.to_string()))
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/refresh.rs"]
mod tests;

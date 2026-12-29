use crate::catalogue::{Catalogues, Sources};
use crate::clock::Clock;
use crate::db::source_days;
use crate::http::chain_expiries::ChainExpiries;
use crate::jobs::market::{self, MarketInputs};
use crate::jobs::past_minutes;
use crate::jobs::runner::{Handler, Outcome, StopOnDrop};
use crate::jobs::share_minutes;
use crate::jobs::transcode;
use crate::jobs::watched_days;
use crate::replay::whatif::installed::WhatIf;
use crate::scan_summary::{ArchiveTally, candle_summary, refused_candle};
use serde_json::Value;
use sqlx::PgPool;
use ssp_core::scan::ScanRecord;
use ssp_core::scan::archive::{ArchiveListing, ArchiveSource, list_archive};
use ssp_core::scan::candles::{
    CandleDecisions, CandleListing, equity_record, equity_source, is_equity_header,
    list_candle_sources, place_of,
};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::{Date, OffsetDateTime};

pub const STOPPED: &str = "market_scan stopped before it scanned every source-day";

pub struct MarketScan {
    pub sources: Sources,
    pub app_data: PathBuf,
    pub catalogues: Arc<Catalogues>,
    pub pool: PgPool,
    pub clock: Arc<dyn Clock>,
    pub cache: Option<PathBuf>,
    pub chain_expiries: Arc<ChainExpiries>,
    pub what_if: WhatIf,
}

pub fn handler(scan: Arc<MarketScan>) -> Handler {
    Arc::new(move |job| {
        let scan = scan.clone();
        Box::pin(async move {
            tracing::info!("market_scan: started, queued {}", job.target.0);
            match scan.run(&job.target.0).await {
                Ok(summary) => Outcome::Done(Some(summary)),
                Err(error) => Outcome::Failed(error),
            }
        })
    })
}

impl MarketScan {
    async fn run(&self, target: &Value) -> Result<Value, String> {
        let pool = &self.pool;
        let inputs = market::inputs(pool, &self.app_data, target).await?;
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_on_drop = StopOnDrop(stop.clone());
        let archive = self.sources.archive.clone();
        let candles = self.sources.candles.as_deref();
        let summary = scan(pool, &archive, candles, &inputs, &stop).await;
        let now = self.clock.now();
        let catalogues = &self.catalogues;
        if let Err(error) = catalogues.rebuild(pool, &self.sources, now).await {
            tracing::warn!("market_scan: the catalogue was not rebuilt: {error}");
        }
        let mut summary = summary?;
        if let Some(cache) = &self.cache {
            let archive = &self.sources.archive;
            let queued = transcode::queue_days(pool, cache, archive, catalogues, &summary, now);
            if let Err(error) = queued.await {
                tracing::warn!("market_scan: no transcode was queued: {error}");
            }
        }
        if let Some(root) = self.sources.candles.clone() {
            let expiries = self.chain_expiries.clone();
            let past = past_minutes::add(pool, &root, &inputs, &stop).await;
            let mut shares = share_minutes::add(pool, &root, &inputs, &stop).await;
            if past_minutes::are_new(&past) || share_minutes::are_new(&shares) {
                summary["what_if_reads_it_again"] =
                    past_minutes::lent_to(&self.what_if, pool).await;
            }
            if share_minutes::are_new(&shares) {
                shares["sizes"] = share_minutes::sizes(&self.what_if).await;
            }
            summary["past_minutes"] = past;
            summary["share_minutes"] = shares;
            summary["what_if_days"] = watched_days::add(pool, &self.what_if, &inputs, &stop).await;
            let stopped = move || stop.load(Ordering::Relaxed);
            blocking(move || expiries.read_indices(&root, stopped)).await?;
        }
        Ok(summary)
    }
}

fn unread(error: impl std::fmt::Display) -> String {
    format!("the scan records were not read: {error}")
}

fn unwritten(error: impl std::fmt::Display) -> String {
    format!("the scan records were not written: {error}")
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| format!("the scan failed: {error}"))
}

pub async fn scan(
    pool: &PgPool,
    archive: &Path,
    candles: Option<&Path>,
    inputs: &MarketInputs,
    stop: &Arc<AtomicBool>,
) -> Result<Value, String> {
    let listed = archive.to_path_buf();
    let listing: ArchiveListing = blocking(move || list_archive(&listed)).await??;
    if !listing.indices_found {
        tracing::warn!(
            "market_scan: {} has no INDICES folder, so no archive day was scanned",
            archive.display()
        );
    }
    let mut scans = source_days::index(pool).await.map_err(unread)?;
    let mut tally = ArchiveTally::default();
    for (date, sources) in listing.by_date {
        if stop.load(Ordering::Relaxed) {
            return Err(STOPPED.to_string());
        }
        let (due, done): (Vec<ArchiveSource>, Vec<ArchiveSource>) = sources
            .into_iter()
            .partition(|source| !scans.accepted(date, &source.source()));
        tally.already += done.len() as u64;
        if due.is_empty() {
            continue;
        }
        let scanned = blocking(move || {
            let records: Vec<ScanRecord> = due.iter().map(ArchiveSource::scan).collect();
            (due, records)
        })
        .await?;
        put_all(pool, &scanned.1).await?;
        for (source, record) in scanned.0.iter().zip(&scanned.1) {
            scans.insert(record);
            tally.note(source, record);
        }
        tracing::info!(
            "market_scan: {date} scanned, {} source-days",
            scanned.1.len()
        );
    }
    let mut days = tally.chains.clone();
    if let Some(span) = inputs.again {
        days.extend(market::days_again(archive, &scans, span, &tally.chains)?);
    }
    days.extend(market::days_without_a_row(archive, &scans, inputs, &days)?);
    let written = (archive.to_path_buf(), inputs.clone(), stop.clone());
    let market = blocking(move || market::write(&written.0, &written.1, &days, &written.2)).await?;
    if stop.load(Ordering::Relaxed) {
        return Err(STOPPED.to_string());
    }
    let candles = match candles {
        Some(root) => scan_candles(pool, root).await?,
        None => Value::Null,
    };
    tracing::info!(
        "market_scan: {} source-days scanned on {} dates, {} accepted, {} already, {} refused, \
         {} left out; {} market rows written in {} merges",
        tally.scanned,
        tally.new_dates.len(),
        tally.accepted,
        tally.already,
        tally.refused.len(),
        tally.left_out.len(),
        market["rows"],
        market["merges"],
    );
    Ok(tally.summary(listing.indices_found, market, candles))
}

async fn put_all(pool: &PgPool, records: &[ScanRecord]) -> Result<(), String> {
    let now = OffsetDateTime::now_utc();
    let mut transaction = pool.begin().await.map_err(unwritten)?;
    for record in records {
        source_days::put(&mut *transaction, record, now)
            .await
            .map_err(unwritten)?;
    }
    transaction.commit().await.map_err(unwritten)
}

async fn scan_candles(pool: &PgPool, root: &Path) -> Result<Value, String> {
    forget_changed(pool, root).await?;
    let listed = root.to_path_buf();
    let listing: CandleListing = blocking(move || list_candle_sources(&listed)).await?;
    let held = source_days::candle_dates(pool, &equity_source())
        .await
        .map_err(unread)?;
    let unread_dates: Vec<Date> = listing
        .by_date
        .iter()
        .filter(|(date, places)| !held.contains(date) && places.iter().any(is_equity_header))
        .map(|(date, _)| *date)
        .collect();
    let read = root.to_path_buf();
    let records = blocking(move || {
        let records = unread_dates.iter().map(|date| equity_record(&read, *date));
        records.collect::<Vec<_>>()
    })
    .await?;
    put_all(pool, &records).await?;
    let mut decisions = CandleDecisions::default();
    for (date, places) in &listing.by_date {
        let stocks = match places.iter().any(is_equity_header) {
            true => source_days::equity_stocks(pool, *date, *date)
                .await
                .map_err(unread)?,
            false => BTreeSet::new(),
        };
        decisions.decide_date(places, &stocks);
    }
    let refused = source_days::refused_candles(pool).await.map_err(unread)?;
    let refused = refused
        .iter()
        .map(|day| refused_candle(&day.source, day.date, &day.reason));
    Ok(candle_summary(root, listing, decisions, refused.collect()))
}

async fn forget_changed(pool: &PgPool, root: &Path) -> Result<(), String> {
    let refused = source_days::refused_candles(pool).await.map_err(unread)?;
    for day in refused {
        let file = place_of(&day.source, day.date).map(|place| root.join(place.relative()));
        let changed = match file.as_ref().map(std::fs::metadata) {
            None => true,
            Some(Err(error)) => error.kind() == ErrorKind::NotFound,
            Some(Ok(found)) => found
                .modified()
                .map(OffsetDateTime::from)
                .is_ok_and(|modified| modified > day.scanned_at),
        };
        if changed {
            source_days::delete(pool, day.date, &day.source)
                .await
                .map_err(unwritten)?;
        }
    }
    Ok(())
}

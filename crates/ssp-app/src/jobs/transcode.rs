use crate::catalogue::Catalogues;
use crate::clock::Clock;
use crate::db::settings;
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::runner::{Handler, Outcome, StopOnDrop};
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::registry::table::Registry;
use ssp_core::store::budget::{Enforced, StoredDay};
use ssp_core::store::codec::Codec;
use ssp_core::store::column::Encoding;
use ssp_core::store::layout::Orientation;
use ssp_core::store::manifest::ManifestError;
use ssp_core::store::publication::{Build, Catalog, Expected};
use ssp_core::store::transcode::{Job, TranscodeError};
use ssp_core::store::transcode_day::transcode_day;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::macros::format_description;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub const LIMIT_BYTES: usize = 64 << 20;
pub const ENCODING: Encoding = Encoding {
    capacity: 1024,
    orientation: Orientation::SecurityMajor,
    codec: Codec::Lz4,
};
pub const GIB_SHIFT: u32 = 30;
const STOPPED: &str = "the transcode was stopped";

pub struct Transcoder {
    pub pool: PgPool,
    pub cache: PathBuf,
    pub archive: PathBuf,
    pub catalogues: Arc<Catalogues>,
    pub clock: Arc<dyn Clock>,
}

struct Work {
    job: Uuid,
    cache: PathBuf,
    archive: PathBuf,
    registry: Registry,
    dates: Vec<Date>,
    budget_bytes: u64,
    built_at_ms: u64,
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn bytes_of(gib: i64) -> u64 {
    (gib as u64) << GIB_SHIFT
}

pub fn parse_date(text: &str) -> Option<Date> {
    Date::parse(text, format_description!("[year]-[month]-[day]")).ok()
}

fn dates_of(target: &Value) -> Result<Vec<Date>, String> {
    let named = target["dates"].as_array().ok_or("the job names no dates")?;
    named
        .iter()
        .map(|date| {
            date.as_str()
                .and_then(parse_date)
                .ok_or_else(|| format!("the job's date {date} is not a date"))
        })
        .collect()
}

pub fn days_of(cache: &Path) -> Result<Vec<StoredDay>, ManifestError> {
    Catalog::open(cache, LIMIT_BYTES)?.days()
}

pub fn enforce(cache: &Path, budget_bytes: u64) -> Result<Enforced, ManifestError> {
    Catalog::open(cache, LIMIT_BYTES)?.enforce(budget_bytes)
}

pub fn evict(cache: &Path, dates: &[Date]) -> Result<Enforced, ManifestError> {
    Catalog::open(cache, LIMIT_BYTES)?.evict(dates)
}

fn build_day(work: &Work, date: Date, stop: &AtomicBool) -> Result<(), TranscodeError> {
    let id = format!("{}{}", work.job.simple(), date.to_string().replace('-', ""));
    let build = Build::begin(&work.cache, &work.archive, date, &id, LIMIT_BYTES)?;
    let stopped = || stop.load(Ordering::Relaxed);
    let job = Job {
        build: &build,
        encoding: ENCODING,
        limit: LIMIT_BYTES,
        stop: &stopped,
    };
    transcode_day(&job, &work.registry, work.built_at_ms, Expected::Absent)?;
    Ok(())
}

fn build_days(work: &Work, stop: &AtomicBool) -> Result<Value, String> {
    let catalog = Catalog::open(&work.cache, LIMIT_BYTES).map_err(text)?;
    catalog.discard_abandoned().map_err(text)?;
    let days = catalog.days().map_err(text)?;
    let stored: BTreeSet<Date> = days.iter().map(|day| day.date).collect();
    let (mut built, mut already, mut refused, mut evicted) = (vec![], vec![], vec![], vec![]);
    for date in &work.dates {
        if stored.contains(date) {
            already.push(date.to_string());
            continue;
        }
        match build_day(work, *date, stop) {
            Ok(()) => built.push(date.to_string()),
            Err(TranscodeError::Stopped) => return Err(STOPPED.to_string()),
            Err(error) => {
                tracing::warn!("transcode: {date} stays in the archive: {error}");
                let kind = error.kind();
                refused.push(json!({"date": date.to_string(), "kind": kind, "error": text(error)}));
            }
        }
        let enforced = catalog.enforce(work.budget_bytes).map_err(text)?;
        evicted.extend(enforced.evicted.iter().map(Date::to_string));
    }
    Ok(json!({"built": built, "already": already, "refused": refused, "evicted": evicted}))
}

pub fn handler(transcoder: Arc<Transcoder>) -> Handler {
    Arc::new(move |job| {
        let transcoder = transcoder.clone();
        Box::pin(async move {
            transcoder
                .attempt(&job)
                .await
                .map_or_else(Outcome::Failed, |summary| Outcome::Done(Some(summary)))
        })
    })
}

impl Transcoder {
    async fn attempt(&self, job: &JobRow) -> Result<Value, String> {
        let budget = settings::cache_budget_gib(&self.pool)
            .await
            .map_err(text)?
            .ok_or("cache_budget_gib is not set, so nothing is transcoded")?;
        let registry = self
            .catalogues
            .registry()
            .ok_or("the registry is not read yet")?;
        let work = Work {
            job: job.id,
            cache: self.cache.clone(),
            archive: self.archive.clone(),
            registry,
            dates: dates_of(&job.target.0)?,
            budget_bytes: bytes_of(budget),
            built_at_ms: (self.clock.now().unix_timestamp_nanos() / 1_000_000) as u64,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_on_drop = StopOnDrop(stop.clone());
        tokio::task::spawn_blocking(move || build_days(&work, &stop))
            .await
            .map_err(text)?
    }
}

pub async fn queue_new_days(
    pool: &PgPool,
    summary: &Value,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let dates = summary["new_dates"].as_array().cloned().unwrap_or_default();
    if dates.is_empty() || settings::cache_budget_gib(pool).await?.is_none() {
        return Ok(());
    }
    let mut connection = pool.acquire().await?;
    let target = json!({ "dates": dates });
    queue::enqueue(&mut connection, None, Kind::Transcode, &target, now).await?;
    tracing::info!("jobs: transcode queued for {} new days", dates.len());
    Ok(())
}

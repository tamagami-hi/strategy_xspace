use crate::check::{COMPLETE, REFUSED};
use crate::cli::StoreArgs;
use crate::register::peak_rss_kib;
use serde::Serialize;
use ssp_core::archive::chain::columns::{Column, PriceField, Side};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{MatrixKind, Underlying, list_chain_days, matrix_day_files};
use ssp_core::clock::{Clock, DaySource, Opens};
use ssp_core::registry::key::Index;
use ssp_core::registry::log::{LOG_FILE, read_log};
use ssp_core::registry::register::source_of;
use ssp_core::registry::table::Registry;
use ssp_core::store::codec::Codec;
use ssp_core::store::column::ColumnFile;
use ssp_core::store::day_source::{StoreAccess, StoredDaySource};
use ssp_core::store::layout::Orientation;
use ssp_core::store::manifest::{DayManifest, ManifestError, SourceManifest};
use ssp_core::store::publication::{Build, Catalog, Expected};
use ssp_core::store::read::StoredSource;
use ssp_core::store::transcode::{Job, TranscodeError, transcode_chain};
use ssp_core::store::transcode_matrix::transcode_matrix;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use time::Date;

const SEEKS: u32 = 64;
const WALKED_STRIKES: usize = 10;
const REPLAYED_DAY: Duration = Duration::from_secs(2);
const COLUMNS: [Column; 3] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
];

#[derive(Debug, Serialize)]
struct SourceReport {
    source: String,
    seconds: f64,
    frames: u64,
    securities: usize,
    files: usize,
    bytes: u64,
    peak_rss_kib: Option<u64>,
}

#[derive(Debug, Serialize)]
struct DayReport {
    date: String,
    generation: String,
    publish_seconds: f64,
    sources: Vec<SourceReport>,
}

#[derive(Debug, Serialize)]
struct ReadReport {
    date: String,
    source: String,
    seek_mean_ms: f64,
    seek_max_ms: f64,
    one_security_day_ms: f64,
    stored_open_ms: f64,
    stored_walk_ms: f64,
    archive_open_ms: f64,
    crossing_ms: Option<f64>,
    crossing_replayed_ms: Option<f64>,
    peak_rss_kib: Option<u64>,
}

#[derive(Debug, Serialize)]
struct Report {
    capacity: u32,
    codec: &'static str,
    orientation: &'static str,
    limit_bytes: usize,
    days: Vec<DayReport>,
    reads: Option<ReadReport>,
}

pub fn run_store(args: &StoreArgs, out: &mut impl Write) -> u8 {
    let written = measured(args).and_then(|report| {
        serde_json::to_writer_pretty(&mut *out, &report).map_err(|error| error.to_string())?;
        writeln!(out).map_err(|error| error.to_string())
    });
    match written {
        Ok(()) => COMPLETE,
        Err(error) => {
            tracing::error!("check store: {error}");
            REFUSED
        }
    }
}

fn measured(args: &StoreArgs) -> Result<Report, String> {
    let log = args.registry.join(LOG_FILE);
    let bytes = fs::read(&log).map_err(|error| format!("{}: {error}", log.display()))?;
    let registry = read_log(&bytes).registry;
    let limit = args.limit_mib << 20;
    let dates = days_of(args)?;
    let mut days = Vec::with_capacity(dates.len());
    for date in &dates {
        days.push(day_report(args, &registry, *date, limit).map_err(|error| error.to_string())?);
    }
    let reads = match dates.first() {
        Some(date) => Some(read_report(args, *date, &dates, limit)?),
        None => None,
    };
    Ok(Report {
        capacity: args.encoding.capacity,
        codec: match args.encoding.codec {
            Codec::Lz4 => "lz4",
            Codec::ZstdLevel1 => "zstd1",
        },
        orientation: match args.encoding.orientation {
            Orientation::SecurityMajor => "security",
            Orientation::SecondMajor => "second",
        },
        limit_bytes: limit,
        days,
        reads,
    })
}

fn days_of(args: &StoreArgs) -> Result<Vec<Date>, String> {
    let listing =
        list_chain_days(&args.archive, Some(args.underlying)).map_err(|error| error.to_string())?;
    Ok(listing
        .days
        .iter()
        .map(|day| day.date)
        .filter(|date| (args.from..=args.to).contains(date))
        .collect())
}

fn seconds_since(started: Instant) -> f64 {
    started.elapsed().as_secs_f64()
}

fn millis_since(started: Instant) -> f64 {
    seconds_since(started) * 1e3
}

fn source_report((source, manifest): &(String, SourceManifest), started: Instant) -> SourceReport {
    SourceReport {
        source: source.clone(),
        seconds: seconds_since(started),
        frames: manifest.frames,
        securities: manifest.ids.len(),
        files: manifest.files.len(),
        bytes: manifest.files.values().map(|file| file.bytes).sum(),
        peak_rss_kib: peak_rss_kib(),
    }
}

fn day_report(
    args: &StoreArgs,
    registry: &Registry,
    date: Date,
    limit: usize,
) -> Result<DayReport, TranscodeError> {
    let build = Build::begin(&args.cache, &args.archive, date, "check", limit)?;
    let job = Job {
        build: &build,
        encoding: args.encoding,
        limit,
        stop: &|| false,
    };
    let mut sources = BTreeMap::new();
    let mut reports = Vec::new();
    let listing = list_chain_days(&args.archive, None).map_err(ManifestError::from)?;
    for day in listing.days.iter().filter(|day| day.date == date) {
        if Index::classified(day.underlying).is_some() {
            let started = Instant::now();
            let built = transcode_chain(&job, day.underlying, registry)?;
            reports.push(source_report(&built, started));
            sources.insert(built.0, built.1);
        }
    }
    for kind in [MatrixKind::IndexFno, MatrixKind::Stocks] {
        let found = matrix_day_files(&args.archive, kind, date).map_err(ManifestError::from)?;
        if found.is_some() {
            let started = Instant::now();
            let built = transcode_matrix(&job, kind, registry)?;
            reports.push(source_report(&built, started));
            sources.insert(built.0, built.1);
        }
    }
    let built_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    let manifest = DayManifest::new(date, built_at_ms, sources)?;
    let started = Instant::now();
    let published = build.publish(&manifest, Expected::Absent)?;
    Ok(DayReport {
        date: date.to_string(),
        generation: published.generation,
        publish_seconds: seconds_since(started),
        sources: reports,
    })
}

fn stored_source(args: &StoreArgs, date: Date, limit: usize) -> Result<StoredSource, String> {
    let source = source_of(args.underlying);
    let catalog = Catalog::open(&args.cache, limit).map_err(|error| error.to_string())?;
    let place = catalog
        .locate(date, &source, &args.archive, true)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{source} {date} is not stored"))?;
    StoredSource::open(place, &source, date, limit).map_err(|error| error.to_string())
}

fn one_second(column: &ColumnFile<fs::File>, second: u32, limit: usize) -> Result<usize, String> {
    let (index, row) = column
        .place(second)
        .ok_or_else(|| format!("second {second} is outside the column"))?;
    let block = column
        .block(index, limit)
        .map_err(|error| error.to_string())?;
    let securities = block.layout().securities();
    let mut known = 0;
    for security in 0..securities {
        let value = block
            .price(security, row)
            .map_err(|error| error.to_string())?;
        known += usize::from(value.is_some());
    }
    Ok(known)
}

fn one_security(
    column: &ColumnFile<fs::File>,
    security: u32,
    limit: usize,
) -> Result<usize, String> {
    let capacity = column.encoding().capacity;
    let mut known = 0;
    for index in 0..column.shape().blocks(capacity) {
        let block = column
            .block(index, limit)
            .map_err(|error| error.to_string())?;
        for row in 0..block.layout().seconds() {
            let value = block
                .price(security, row)
                .map_err(|error| error.to_string())?;
            known += usize::from(value.is_some());
        }
    }
    Ok(known)
}

fn walk(day: &DayColumns) -> usize {
    let mut known = 0;
    for frame in 0..day.len() {
        for position in 0..day.width(frame).min(WALKED_STRIKES) {
            for side in [Side::Call, Side::Put] {
                known += usize::from(day.price(frame, side, PriceField::Ltp, position).is_some());
            }
        }
    }
    known
}

fn plain_source(archive: &Path, underlying: Underlying) -> DaySource {
    DaySource {
        archive: archive.to_path_buf(),
        underlying,
        columns: COLUMNS.to_vec(),
        day_budget_bytes: usize::MAX,
    }
}

fn read_report(
    args: &StoreArgs,
    date: Date,
    dates: &[Date],
    limit: usize,
) -> Result<ReadReport, String> {
    let stored = stored_source(args, date, limit)?;
    let column = stored.column("ltp").map_err(|error| error.to_string())?;
    let shape = column.shape();
    let (mut total, mut worst) = (0.0f64, 0.0f64);
    for seek in 0..SEEKS {
        let second = shape.first + shape.span / SEEKS * seek;
        let started = Instant::now();
        one_second(&column, second, limit)?;
        let spent = millis_since(started);
        total += spent;
        worst = worst.max(spent);
    }
    let started = Instant::now();
    one_security(&column, 0, limit)?;
    let one_security_day_ms = millis_since(started);
    let access = StoreAccess {
        cache: args.cache.clone(),
        limit,
        allow_untrusted: true,
    };
    let source = StoredDaySource {
        source: plain_source(&args.archive, args.underlying),
        store: access,
    };
    let started = Instant::now();
    let day = source.open(date).map_err(|error| error.to_string())?;
    let stored_open_ms = millis_since(started);
    let started = Instant::now();
    walk(&day);
    let stored_walk_ms = millis_since(started);
    drop(day);
    let started = Instant::now();
    plain_source(&args.archive, args.underlying)
        .open(date)
        .map_err(|error| error.to_string())?;
    let archive_open_ms = millis_since(started);
    Ok(ReadReport {
        date: date.to_string(),
        source: source_of(args.underlying),
        seek_mean_ms: total / f64::from(SEEKS),
        seek_max_ms: worst,
        one_security_day_ms,
        stored_open_ms,
        stored_walk_ms,
        archive_open_ms,
        crossing_ms: crossing_ms(source.clone(), dates, Duration::ZERO)?,
        crossing_replayed_ms: crossing_ms(source, dates, REPLAYED_DAY)?,
        peak_rss_kib: peak_rss_kib(),
    })
}

fn crossing_ms(
    source: StoredDaySource,
    dates: &[Date],
    replayed_for: Duration,
) -> Result<Option<f64>, String> {
    let [first, second, ..] = dates else {
        return Ok(None);
    };
    let mut clock = Clock::new(source, [*first, *second]);
    let (_, day) = clock.next_day().ok_or("the clock has no first day")?;
    let day = day.map_err(|error| error.to_string())?;
    walk(&day);
    thread::sleep(replayed_for);
    drop(day);
    let started = Instant::now();
    let (_, next) = clock.next_day().ok_or("the clock has no second day")?;
    next.map_err(|error| error.to_string())?;
    Ok(Some(millis_since(started)))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_store.rs"]
mod tests;

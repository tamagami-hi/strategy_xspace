use crate::admin_rows::{AdminRows, read_admin_rows};
use crate::check::{COMPLETE, REFUSED, USAGE_ERROR};
use crate::cli::{RegisterArgs, USAGE};
use crate::register_report::{
    DifferenceReport, GroupReport, IdsReport, LogReport, RebuildReport, Records, RefusedReport,
    Registered, Report, SourceDayReport, Timing, candle_report, catalogue_report, market_report,
};
use ssp_core::archive::check::{ErrorReport, IgnoredReport};
use ssp_core::archive::layout::INDICES;
use ssp_core::registry::candles::register_candles;
use ssp_core::registry::log::{LogRead, read_log};
use ssp_core::registry::rebuild::{Rebuild, rebuild_check_with};
use ssp_core::registry::register::{Registration, SourceDay, register_archive, source_of};
use ssp_core::registry::summary::{Group, groups};
use ssp_core::registry::writer::{Opened, RegistryWriter};
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use time::Date;

const STATUS: &str = "/proc/self/status";

pub fn run_register(args: &RegisterArgs, out: &mut impl Write) -> u8 {
    let started = Instant::now();
    if !args.registry.is_dir() {
        let folder = args.registry.display();
        eprintln!("ssp-app: the registry folder {folder} does not exist\n{USAGE}");
        return USAGE_ERROR;
    }
    let rows = match args.admin.as_deref().map(read_admin_rows).transpose() {
        Ok(rows) => rows.unwrap_or_default(),
        Err(error) => {
            eprintln!("ssp-app: {error}\n{USAGE}");
            return USAGE_ERROR;
        }
    };
    let mut report = Report {
        archive: args.archive.display().to_string(),
        registry: args.registry.display().to_string(),
        version: env!("CARGO_PKG_VERSION"),
        indices_found: args.archive.join(INDICES).is_dir(),
        registered: Registered::default(),
        already_registered: 0,
        registered_source_days: Vec::new(),
        refused: Vec::new(),
        unclassified: Vec::new(),
        ignored: Vec::new(),
        log: None,
        ids: None,
        rebuild: None,
        candles: None,
        market: None,
        catalogue: None,
        timing: Timing::default(),
        peak_rss_kib: None,
    };
    if !report.indices_found {
        tracing::warn!("check register: no INDICES folder under {}", report.archive);
        return finish(report, started, out);
    }
    let mut writer = match RegistryWriter::open(&args.registry) {
        Ok(writer) => writer,
        Err(error) => {
            tracing::error!("check register: {error}");
            return REFUSED;
        }
    };
    let registering = Instant::now();
    let registration = match register_archive(&args.archive, &mut writer) {
        Ok(registration) => registration,
        Err(error) => {
            tracing::error!("check register: {error}");
            return REFUSED;
        }
    };
    if let Some(root) = &args.candles {
        match register_candles(root, &mut writer) {
            Ok(candles) => report.candles = Some(candle_report(root, &candles)),
            Err(error) => {
                tracing::error!("check register: {error}");
                return REFUSED;
            }
        }
    }
    report.timing.register_ms = millis(registering.elapsed());
    let rebuilding = Instant::now();
    let candles = args.candles.as_deref();
    let rebuild = rebuild_check_with(&args.archive, candles, &args.registry);
    report.timing.rebuild_ms = millis(rebuilding.elapsed());
    let read = match fs::read(writer.log_path()) {
        Ok(bytes) => read_log(&bytes),
        Err(error) => {
            let log = writer.log_path().display();
            tracing::error!("check register: the log {log} could not be read: {error}");
            return REFUSED;
        }
    };
    add_registration(&mut report, registration);
    report.log = Some(log_report(writer.log_path(), &read, writer.opened()));
    report.ids = Some(ids_report(&read));
    report.rebuild = Some(rebuild_report(&rebuild, report.timing.rebuild_ms));
    if let Err(error) = add_market_and_catalogue(&mut report, args, &read, &rows) {
        tracing::error!("check register: {error}");
        return REFUSED;
    }
    let code = finish(report, started, out);
    drop(writer);
    code
}

fn finish(mut report: Report, started: Instant, out: &mut impl Write) -> u8 {
    report.peak_rss_kib = peak_rss_kib();
    report.timing.wall_ms = millis(started.elapsed());
    if let Err(error) = write_report(&report, out) {
        tracing::error!("check register: the report could not be written: {error}");
        return REFUSED;
    }
    summarise(&report);
    let reproduced = report
        .rebuild
        .as_ref()
        .is_some_and(|rebuild| rebuild.reproduced);
    let rows_missing = report
        .market
        .as_ref()
        .is_some_and(|market| market.days_without_a_row > 0);
    let candles_refused = report
        .candles
        .as_ref()
        .is_some_and(|candles| !candles.refused.is_empty());
    let refused = !report.refused.is_empty() || candles_refused;
    if report.indices_found && !refused && reproduced && !rows_missing {
        COMPLETE
    } else {
        REFUSED
    }
}

fn add_market_and_catalogue(
    report: &mut Report,
    args: &RegisterArgs,
    read: &LogRead,
    rows: &AdminRows,
) -> Result<(), String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let as_of_ts = u64::try_from(now.as_millis()).unwrap_or(u64::MAX);
    report.catalogue = Some(catalogue_report(
        &args.archive,
        &read.registry,
        rows,
        as_of_ts,
    )?);
    if let Some(data) = &args.data {
        report.market = Some(market_report(&args.archive, &read.registry, data, rows)?);
    }
    Ok(())
}

fn add_registration(report: &mut Report, registration: Registration) {
    report.registered = Registered {
        dates: registration.dates,
        source_days: registration.source_days,
        new_keys: registration.new_keys,
    };
    report.already_registered = registration.already_registered;
    let chains = registration.refused.iter().map(|day| RefusedReport {
        source: source_of(day.underlying),
        underlying: Some(day.underlying.name().to_string()),
        date: day.date.to_string(),
        error: ErrorReport {
            kind: day.error.kind(),
            detail: day.error.to_string(),
        },
    });
    let matrices = registration.matrix_refused.iter().map(|day| RefusedReport {
        source: day.kind.folder().to_string(),
        underlying: None,
        date: day.date.to_string(),
        error: ErrorReport {
            kind: day.error.kind(),
            detail: day.error.to_string(),
        },
    });
    report.refused = chains.chain(matrices).collect();
    let registered = registration.registered.iter().map(source_day);
    let matrices = registration
        .matrix_registered
        .iter()
        .map(|day| SourceDayReport {
            source: day.kind.folder().to_string(),
            underlying: None,
            date: day.date.to_string(),
            underlyings: None,
        });
    report.registered_source_days = registered.chain(matrices).collect();
    let unclassified = registration.unclassified.iter().map(source_day);
    let matrices = registration
        .matrix_unclassified
        .iter()
        .map(|day| SourceDayReport {
            source: day.kind.folder().to_string(),
            underlying: None,
            date: day.date.to_string(),
            underlyings: Some(
                day.underlyings
                    .iter()
                    .map(|u| u.name().to_string())
                    .collect(),
            ),
        });
    report.unclassified = unclassified.chain(matrices).collect();
    report.ignored = registration
        .ignored
        .iter()
        .map(|ignored| IgnoredReport {
            path: ignored.relative.clone(),
            reason: ignored.reason.name(),
        })
        .collect();
}

fn source_day(day: &SourceDay) -> SourceDayReport {
    SourceDayReport {
        source: source_of(day.underlying),
        underlying: Some(day.underlying.name().to_string()),
        date: day.date.to_string(),
        underlyings: None,
    }
}

fn log_report(path: &Path, read: &LogRead, opened: Opened) -> LogReport {
    LogReport {
        file: path.display().to_string(),
        bytes: read.length,
        created_unix_ms: opened.created_unix_ms,
        truncated_bytes: opened.truncated_bytes,
        records: Records {
            key: read.records.key,
            day: read.records.day,
            attribute: read.records.attribute,
        },
    }
}

fn ids_report(read: &LogRead) -> IdsReport {
    IdsReport {
        total: read.registry.assigned(),
        groups: groups(&read.registry).iter().map(group_report).collect(),
    }
}

fn group_report(group: &Group) -> GroupReport {
    GroupReport {
        underlying: group.underlying.clone(),
        kind: group.kind.name(),
        ids: group.ids,
        first_id: group.first_id,
        last_id: group.last_id,
        first_key: group.first_key.clone(),
        last_key: group.last_key.clone(),
        first_day_seen: group.first_day_seen.map(date_text),
        last_day_seen: group.last_day_seen.map(date_text),
    }
}

fn rebuild_report(rebuild: &Rebuild, ms: f64) -> RebuildReport {
    RebuildReport {
        reproduced: rebuild.reproduced(),
        source_days: rebuild.source_days,
        keys: rebuild.keys,
        withdrawn: rebuild.withdrawn,
        difference: rebuild
            .difference
            .as_ref()
            .map(|difference| DifferenceReport {
                date: difference.date.map(date_text),
                source: difference.source.clone(),
                detail: difference.detail.clone(),
            }),
        ms,
    }
}

fn write_report(report: &Report, out: &mut impl Write) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, report)?;
    writeln!(out)?;
    out.flush()
}

fn summarise(report: &Report) {
    let (Some(log), Some(ids), Some(rebuild)) = (&report.log, &report.ids, &report.rebuild) else {
        return;
    };
    let registered = &report.registered;
    let outcome = if rebuild.reproduced {
        "reproduced"
    } else {
        "differs"
    };
    let peak = report
        .peak_rss_kib
        .map_or_else(|| "unmeasured".to_string(), |kib| kib.to_string());
    tracing::info!(
        "check register: {} source-days on {} dates registered ({} already, {} refused, \
         {} unclassified), {} new keys, {} ids, {} bytes; rebuild {outcome} over {} source-days, \
         {} taken as withdrawn; peak RSS {peak} KiB; {:.0} ms",
        registered.source_days,
        registered.dates,
        report.already_registered,
        report.refused.len(),
        report.unclassified.len(),
        registered.new_keys,
        ids.total,
        log.bytes,
        rebuild.source_days,
        rebuild.withdrawn,
        report.timing.wall_ms,
    );
}

pub fn peak_rss_kib() -> Option<u64> {
    vm_hwm_kib(&fs::read_to_string(STATUS).ok()?)
}

pub fn vm_hwm_kib(status: &str) -> Option<u64> {
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?;
    let mut words = line.split_whitespace();
    let kib = words.next()?.parse().ok()?;
    (words.next() == Some("kB") && words.next().is_none()).then_some(kib)
}

fn date_text(date: Date) -> String {
    date.to_string()
}

fn millis(time: Duration) -> f64 {
    (time.as_secs_f64() * 1e6).round() / 1e3
}

#[cfg(test)]
#[path = "../../../tests/unit/app/register.rs"]
mod tests;

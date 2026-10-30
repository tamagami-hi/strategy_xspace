use crate::cli::{DecodeArgs, USAGE};
use ssp_core::archive::check::{CheckError, Filter, Report, decode_archive};
use ssp_core::archive::layout::Underlying;
use std::io::{self, Write};

pub const COMPLETE: u8 = 0;
pub const REFUSED: u8 = 1;
pub const USAGE_ERROR: u8 = 2;

pub fn run_decode(args: &DecodeArgs, out: &mut impl Write) -> u8 {
    let underlying = match args.underlying.as_deref() {
        None => None,
        Some(name) => match Underlying::from_name(name) {
            Some(underlying) => Some(underlying),
            None => return usage(&format!("the archive has no folder INDICES/{name}")),
        },
    };
    let filter = Filter {
        underlying,
        from: args.from,
        to: args.to,
    };
    let report = match decode_archive(&args.archive, &filter) {
        Ok(report) => report,
        Err(error @ CheckError::NoUnderlyingFolder(_)) => return usage(&error.to_string()),
        Err(error) => {
            tracing::error!("check decode: {error}");
            return REFUSED;
        }
    };
    if let Err(error) = write_report(&report, out) {
        tracing::error!("check decode: the report could not be written: {error}");
        return REFUSED;
    }
    summarise(&report);
    if report.complete() { COMPLETE } else { REFUSED }
}

fn usage(reason: &str) -> u8 {
    eprintln!("ssp-app: {reason}\n{USAGE}");
    USAGE_ERROR
}

fn write_report(report: &Report, out: &mut impl Write) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, report)?;
    writeln!(out)?;
    out.flush()
}

fn summarise(report: &Report) {
    if !report.indices_found() {
        tracing::warn!("check decode: no INDICES folder under {}", report.archive);
        return;
    }
    let totals = &report.totals;
    let rate = totals.raw_mb_per_s.map_or_else(
        || "unmeasured".to_string(),
        |rate| format!("{rate:.1} MB/s"),
    );
    tracing::info!(
        "check decode: {} files ({} refused), {} days ({} refused), {} frames kept, \
         {} refused, {} duplicates, {} torn tails, {:.1} MB raw in {:.0} ms, {rate}",
        totals.files,
        totals.files_refused,
        totals.days,
        totals.days_refused,
        totals.kept_frames,
        totals.refused_frames,
        totals.duplicates,
        totals.torn_tails,
        totals.raw_bytes as f64 / 1e6,
        totals.decode_ms,
    );
}

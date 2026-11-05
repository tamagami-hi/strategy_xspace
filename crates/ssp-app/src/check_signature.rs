use crate::admin_rows::read_admin_rows;
use crate::check::{COMPLETE, REFUSED, USAGE_ERROR};
use crate::cli::{SignatureArgs, USAGE};
use crate::register::peak_rss_kib;
use crate::signature::{DayPoint, INTERVALS, Total, day_signature, unbroken_runs};
use serde::Serialize;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::list_chain_days;
use ssp_core::calendar::days::IndexDay;
use ssp_core::clock::session_frames;
use ssp_core::exchange::{UnderlyingKind, exchange_of};
use ssp_core::tables::{Segment, SessionRow, session_in_force};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;
use std::time::Instant;
use time::Date;

const FORM: &str = "at k seconds, the mean over the k offsets of the realised variance on that \
                    offset's k-second grid; each grid runs from the first to the last second of \
                    each unbroken run of known seconds of the session, with its stub returns at \
                    both ends, so every one-second return counts once per offset and nothing is \
                    rescaled; returns counts the whole k-second returns; the days weigh equally \
                    and every point averages the same days";

#[derive(Debug, Serialize)]
struct Report {
    archive: String,
    admin: String,
    version: &'static str,
    date_from: Option<String>,
    date_to: Option<String>,
    form: &'static str,
    underlyings: Vec<Measured>,
    elapsed_ms: u128,
    peak_rss_kib: Option<u64>,
}

#[derive(Debug, Serialize)]
struct Measured {
    underlying: String,
    days_used: u64,
    left_out: Vec<LeftOut>,
    points: Vec<Point>,
}

#[derive(Debug, Serialize)]
struct LeftOut {
    date: String,
    reason: &'static str,
    detail: String,
}

#[derive(Debug, Serialize)]
struct Point {
    interval_seconds: usize,
    days: u64,
    returns: u64,
    realised_variance: Option<f64>,
}

#[derive(Default)]
struct Tally {
    days_used: u64,
    left_out: Vec<LeftOut>,
    totals: [Total; INTERVALS.len()],
}

impl Tally {
    fn counted(&mut self, points: &[DayPoint]) {
        self.days_used += 1;
        for (total, point) in self.totals.iter_mut().zip(points) {
            *total = total.with(*point);
        }
    }

    fn measured(self, underlying: String) -> Measured {
        let points = INTERVALS
            .iter()
            .zip(self.totals)
            .map(|(interval, total)| Point {
                interval_seconds: *interval,
                days: total.days,
                returns: total.returns,
                realised_variance: total.mean(),
            })
            .collect();
        Measured {
            underlying,
            days_used: self.days_used,
            left_out: self.left_out,
            points,
        }
    }
}

pub fn run_signature(args: &SignatureArgs, out: &mut impl Write) -> u8 {
    let started = Instant::now();
    let rows = match read_admin_rows(&args.admin) {
        Ok(rows) => rows,
        Err(reason) => {
            eprintln!("ssp-app: {reason}\n{USAGE}");
            return USAGE_ERROR;
        }
    };
    let archive = &args.days.archive;
    let listing = match list_chain_days(archive, args.days.underlying) {
        Ok(listing) => listing,
        Err(error) => {
            tracing::error!("check signature: {}: {error}", archive.display());
            return REFUSED;
        }
    };
    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    for files in listing.days {
        if !within(args, files.date) {
            continue;
        }
        let tally = tallies
            .entry(files.underlying.name().to_string())
            .or_default();
        let day = IndexDay::read(files);
        match points_of(archive, &day, &rows.sessions) {
            Ok(points) => tally.counted(&points),
            Err((reason, detail)) => tally.left_out.push(LeftOut {
                date: day.files.date.to_string(),
                reason,
                detail,
            }),
        }
    }
    let underlyings: Vec<Measured> = tallies
        .into_iter()
        .map(|(name, tally)| tally.measured(name))
        .collect();
    let any_used = underlyings.iter().any(|measured| measured.days_used > 0);
    let report = Report {
        archive: archive.display().to_string(),
        admin: args.admin.display().to_string(),
        version: env!("CARGO_PKG_VERSION"),
        date_from: args.days.from.map(|date| date.to_string()),
        date_to: args.days.to.map(|date| date.to_string()),
        form: FORM,
        underlyings,
        elapsed_ms: started.elapsed().as_millis(),
        peak_rss_kib: peak_rss_kib(),
    };
    if let Err(error) = write_report(&report, out) {
        tracing::error!("check signature: the report could not be written: {error}");
        return REFUSED;
    }
    if any_used { COMPLETE } else { REFUSED }
}

fn within(args: &SignatureArgs, date: Date) -> bool {
    args.days.from.is_none_or(|from| date >= from) && args.days.to.is_none_or(|to| date <= to)
}

fn points_of(
    archive: &Path,
    day: &IndexDay,
    sessions: &[SessionRow],
) -> Result<Vec<DayPoint>, (&'static str, String)> {
    if let Some(error) = day.error() {
        return Err(("refused", error.to_string()));
    }
    if day.axis_untrusted() {
        return Err((
            "axis_untrusted",
            "a schema-1 day stays out of runs (SRC-7)".to_string(),
        ));
    }
    let (underlying, date) = (day.files.underlying, day.files.date);
    let session = exchange_of(UnderlyingKind::Index, underlying.name())
        .and_then(|exchange| session_in_force(sessions, exchange, Segment::Fo, date))
        .ok_or_else(|| {
            (
                "no_session",
                format!("no session row in force for {}", underlying.name()),
            )
        })?;
    let columns = DayColumns::open(archive, underlying, date, &[])
        .map_err(|error| ("refused", error.to_string()))?;
    let inside = session_frames(&columns, session.open, session.close);
    let runs = unbroken_runs(inside.map(|frame| (columns.second(frame), columns.spot(frame))));
    day_signature(&runs, &INTERVALS).ok_or_else(|| {
        (
            "no_returns",
            "no two adjacent seconds of the session have a known spot".to_string(),
        )
    })
}

fn write_report(report: &Report, out: &mut impl Write) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, report)?;
    writeln!(out)?;
    out.flush()
}

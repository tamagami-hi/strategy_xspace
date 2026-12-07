use crate::check::{COMPLETE, REFUSED};
use crate::cli_candles::CandlesArgs;
use crate::register::peak_rss_kib;
use serde::Serialize;
use ssp_core::candles::error::{CandleFileError, CandleRefusal};
use ssp_core::candles::header::Schema;
use ssp_core::candles::names::{Place, Segment, Timeframe};
use ssp_core::candles::read::{Reading, Rows, read_candles, read_chain};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Default, Serialize)]
pub struct SegmentCount {
    pub files: u64,
    pub frames: u64,
}

#[derive(Debug, Serialize)]
pub struct RefusedFile {
    pub file: String,
    pub kind: &'static str,
    pub error: String,
}

#[derive(Debug, Default, Serialize)]
pub struct CandlesReport {
    pub root: String,
    pub files: u64,
    pub files_refused: u64,
    pub frames: u64,
    pub refused_frames: BTreeMap<&'static str, u64>,
    pub skipped: BTreeMap<&'static str, u64>,
    pub segments: BTreeMap<&'static str, SegmentCount>,
    pub compressed_bytes: u64,
    pub body_bytes: u64,
    pub decode_ms: u64,
    pub vm_hwm_kib: Option<u64>,
    pub refused: Vec<RefusedFile>,
    pub unreadable: Vec<String>,
    pub not_walked: Vec<String>,
}

pub fn run_candles(args: &CandlesArgs, out: &mut impl Write) -> u8 {
    let report = check_candles(args);
    if let Err(error) = write_report(&report, out) {
        tracing::error!("check candles: the report could not be written: {error}");
        return REFUSED;
    }
    tracing::info!(
        "check candles: {} files ({} refused), {} frames kept, {} refused, {} skipped, {} ms",
        report.files,
        report.files_refused,
        report.frames,
        report.refused_frames.values().sum::<u64>(),
        report.skipped.values().sum::<u64>(),
        report.decode_ms,
    );
    match report.files_refused == 0 && report.unreadable.is_empty() {
        true => COMPLETE,
        false => REFUSED,
    }
}

pub fn check_candles(args: &CandlesArgs) -> CandlesReport {
    let mut report = CandlesReport {
        root: args.candles.display().to_string(),
        ..CandlesReport::default()
    };
    let mut files = Vec::new();
    for (name, is_folder) in listed(&args.candles, &mut report.unreadable) {
        match is_folder && Timeframe::from_folder(&name).is_some() {
            true => walk(
                &args.candles,
                Path::new(&name),
                &mut files,
                &mut report.unreadable,
            ),
            false => report.not_walked.push(name),
        }
    }
    files.sort();
    let started = Instant::now();
    for relative in files {
        match Place::of_relative(&relative) {
            Ok(place) if wanted(args, &place) => {
                read(&args.candles, &relative, &place, &mut report)
            }
            Ok(_) => {}
            Err(skip) => *report.skipped.entry(skip.name()).or_default() += 1,
        }
    }
    report.decode_ms = started.elapsed().as_millis() as u64;
    report.vm_hwm_kib = peak_rss_kib();
    report
}

fn wanted(args: &CandlesArgs, place: &Place) -> bool {
    args.from.is_none_or(|from| place.date >= from)
        && args.to.is_none_or(|to| place.date <= to)
        && args
            .underlying
            .as_ref()
            .is_none_or(|folder| place.folder.as_ref() == Some(folder))
}

fn read(root: &Path, relative: &Path, place: &Place, report: &mut CandlesReport) {
    let counted = match Schema::of(place.segment) {
        Schema::Chain => read_chain(root, place).map(|day| tally(&day.reading)),
        Schema::Candles => {
            read_candles(root, place, Rows::Symbols(&[])).map(|day| tally(&day.reading))
        }
    };
    report.files += 1;
    match counted {
        Ok(counted) => add(report, place.segment, counted),
        Err(error) => refuse(report, relative, &error),
    }
}

struct Counted {
    frames: u64,
    refused: BTreeMap<CandleRefusal, u64>,
    compressed_bytes: u64,
    body_bytes: u64,
}

fn tally<F>(reading: &Reading<F>) -> Counted {
    Counted {
        frames: reading.frames.len() as u64,
        refused: reading.refused.clone(),
        compressed_bytes: reading.compressed_bytes,
        body_bytes: reading.body_bytes,
    }
}

fn add(report: &mut CandlesReport, segment: Segment, counted: Counted) {
    report.frames += counted.frames;
    report.compressed_bytes += counted.compressed_bytes;
    report.body_bytes += counted.body_bytes;
    for (refusal, count) in counted.refused {
        *report.refused_frames.entry(refusal.name()).or_default() += count;
    }
    let held = report.segments.entry(segment.folder()).or_default();
    held.files += 1;
    held.frames += counted.frames;
}

fn refuse(report: &mut CandlesReport, relative: &Path, error: &CandleFileError) {
    report.files_refused += 1;
    report.refused.push(RefusedFile {
        file: relative.display().to_string(),
        kind: error.kind(),
        error: error.to_string(),
    });
}

fn walk(root: &Path, relative: &Path, files: &mut Vec<PathBuf>, unreadable: &mut Vec<String>) {
    for (name, is_folder) in listed(&root.join(relative), unreadable) {
        let path = relative.join(name);
        match is_folder {
            true => walk(root, &path, files, unreadable),
            false => files.push(path),
        }
    }
}

fn listed(folder: &Path, unreadable: &mut Vec<String>) -> Vec<(String, bool)> {
    let entries = fs::read_dir(folder).and_then(|listing| {
        listing
            .map(|entry| {
                let entry = entry?;
                let is_folder = entry.file_type()?.is_dir();
                Ok((entry.file_name().to_string_lossy().into_owned(), is_folder))
            })
            .collect::<io::Result<Vec<_>>>()
    });
    entries.unwrap_or_else(|error| {
        unreadable.push(format!("{}: {error}", folder.display()));
        Vec::new()
    })
}

fn write_report(report: &CandlesReport, out: &mut impl Write) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, report)?;
    writeln!(out)?;
    out.flush()
}

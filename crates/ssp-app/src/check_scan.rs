use crate::check::{COMPLETE, REFUSED};
use crate::cli::ScanArgs;
use crate::peak::peak_rss_kib;
use crate::scan_summary::{ArchiveTally, candle_summary, refused_candle};
use serde_json::{Value, json};
use ssp_core::archive::layout::INDICES;
use ssp_core::calendar::days::index_days;
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::scan::archive::list_archive;
use ssp_core::scan::candles::scan_candle_root;
use ssp_core::scan::{ScanState, Scanned};
use std::io::Write;
use std::path::Path;

pub fn run_scan(args: &ScanArgs, out: &mut impl Write) -> u8 {
    let summary = match scan(args) {
        Ok(summary) => summary,
        Err(error) => {
            tracing::error!("check scan: {error}");
            return REFUSED;
        }
    };
    let written = serde_json::to_writer(&mut *out, &summary)
        .map_err(std::io::Error::from)
        .and_then(|()| writeln!(out))
        .and_then(|()| out.flush());
    if let Err(error) = written {
        tracing::error!("check scan: the report could not be written: {error}");
        return REFUSED;
    }
    tracing::info!(
        "check scan: {} source-days scanned, {} accepted, {} refused, {} left out; peak RSS {} KiB",
        summary["scanned"],
        summary["accepted"],
        summary["refused"].as_array().map_or(0, Vec::len),
        summary["left_out"].as_array().map_or(0, Vec::len),
        summary["vm_hwm_kib"],
    );
    COMPLETE
}

pub fn scan(args: &ScanArgs) -> Result<Value, String> {
    let listing = list_archive(&args.archive)?;
    let (mut tally, mut scanned) = (ArchiveTally::default(), Scanned::default());
    for sources in listing.by_date.values() {
        for source in sources {
            let record = source.scan();
            tally.note(source, &record);
            scanned.insert(&record);
        }
    }
    let candles = args.candles.as_ref().map(|root| {
        let mut refused = Vec::new();
        let (found, decisions) = scan_candle_root(root, |record| {
            if record.state == ScanState::Refused {
                let reason = record.reason.as_deref().unwrap_or_default();
                refused.push(refused_candle(&record.source, record.date, reason));
            }
        });
        (root, found, decisions, refused)
    });
    let catalogue = catalogue_counts(&args.archive, &scanned)?;
    let peak = peak_rss_kib();
    let candles = candles.map_or(Value::Null, |(root, found, decisions, refused)| {
        candle_summary(root, found, decisions, refused)
    });
    let mut summary = tally.summary(listing.indices_found, Value::Null, candles);
    summary["sources"] = json!(tally.sources);
    summary["catalogue"] = catalogue;
    summary["vm_hwm_kib"] = json!(peak);
    Ok(summary)
}

fn catalogue_counts(archive: &Path, scanned: &Scanned) -> Result<Value, String> {
    let days = if archive.join(INDICES).is_dir() {
        index_days(archive).map_err(|error| error.to_string())?
    } else {
        Vec::new()
    };
    let inputs = Inputs {
        days: &days,
        scans: &scanned.index,
        matrix: &scanned.matrix,
        lot_sizes: &[],
        charges: &[],
        sessions: &[],
    };
    let catalogue = build_catalogue(&inputs, &Query::default(), 0);
    let entries = &catalogue.underlyings;
    let instruments: usize = entries.iter().map(|entry| entry.instruments.len()).sum();
    Ok(json!({"underlyings": entries.len(), "instruments": instruments}))
}

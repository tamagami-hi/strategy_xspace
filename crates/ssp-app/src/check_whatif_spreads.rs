use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, add, begin, head, held, read_with, unwritten, write};
use crate::cli_whatif::SpreadsArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::measure::LeftOut;
use ssp_core::whatif::quotes::QuotePermit;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::spreads::{spreads_csv, spreads_json};
use ssp_core::whatif::threads::spread;

pub(crate) fn counted(args: &SpreadsArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let folder = begin(folders, Some(&args.archive))?;
    let held = held(folders, &rows, args.underlying, least)?.with_quotes(args.archive.clone())?;
    let listing = held.spread_days();
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let read = spread(folders.threads, &listing.days, |day| {
        held.spreads(day).map_err(|reason| (day.day().date, reason))
    });
    let mut days = Vec::new();
    for found in read {
        match found {
            Ok(day) => days.push(day),
            Err(reason) => left_out.push(reason),
        }
    }
    if days.is_empty() {
        let why = json!(reasons(&left_out));
        return Err(format!("no day's bid and ask could be read: {why}"));
    }
    let found = spreads_json(&days);
    let cells = found["cells"].as_array().map_or(0, Vec::len);
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    let inputs = held.quoted_inputs(&listing.days)?;
    report.insert("inputs".to_string(), json!(inputs));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    add(&mut report, read_with(&held));
    add(&mut report, found);
    write_json(&folder.path().join("spreads.json"), &report).map_err(unwritten)?;
    write(&folder, "spreads.csv", &spreads_csv(&days))?;
    let done = folder.finish().map_err(unwritten)?;
    let said = json!({
        "out": done.display().to_string(),
        "days": days.len(),
        "cells": cells,
        "vm_hwm_kib": peak_rss_kib(),
    });
    Ok((COMPLETE, said))
}

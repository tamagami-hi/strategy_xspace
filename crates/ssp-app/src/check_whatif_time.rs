use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, add, begin, head, held, read_with, unwritten, write};
use crate::cli_whatif::TimeArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::decay::{NEAR, decay_of};
use ssp_core::whatif::decay_report::{decay_csv, decay_json};
use ssp_core::whatif::measure::LeftOut;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;

pub(crate) fn timed(args: &TimeArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, args.underlying, least)?;
    let listing = held.free_days();
    let mut near = listing.days;
    near.retain(|day| NEAR.contains(&day.day().days_left));
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let read = spread(folders.threads, &near, |day| {
        let judged = held
            .judged(day)
            .map_err(|reason| (day.day().date, reason))?;
        Ok(decay_of(&judged))
    });
    let mut days = Vec::new();
    for found in read {
        match found {
            Ok(day) => days.push(day),
            Err(reason) => left_out.push(reason),
        }
    }
    if days.is_empty() {
        let why = json!({
            "days": reasons(&left_out),
            "clock": reasons(&held.clock_left_out),
        });
        return Err(format!(
            "no free day with 0 or 1 day left could be read: {why}"
        ));
    }
    let found = decay_json(&days, least.numbers.redraws);
    let outcomes = outcomes(&found);
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    report.insert("inputs".to_string(), json!(held.inputs(&near)));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    add(&mut report, read_with(&held));
    add(&mut report, found);
    write_json(&folder.path().join("time.json"), &report).map_err(unwritten)?;
    write(&folder, "time.csv", &decay_csv(&days))?;
    let done = folder.finish().map_err(unwritten)?;
    let said = json!({
        "out": done.display().to_string(),
        "days": days.len(),
        "rule_used": report["rule_used"],
        "outcomes": outcomes,
        "vm_hwm_kib": peak_rss_kib(),
    });
    Ok((COMPLETE, said))
}

fn outcomes(found: &Value) -> Map<String, Value> {
    let mut counts = Map::new();
    let parts = found["parts"].as_array().into_iter().flatten();
    for part in parts.filter(|part| part["rule"] == found["rule_used"]) {
        if let Some(outcome) = part["outcome"].as_str() {
            let count = counts.get(outcome).and_then(Value::as_u64).unwrap_or(0);
            counts.insert(outcome.to_string(), json!(count + 1));
        }
    }
    counts
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_time.rs"]
mod tests;

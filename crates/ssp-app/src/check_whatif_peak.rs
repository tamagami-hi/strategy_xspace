use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, MARKS, add, begin, head, held, read_with, unwritten, write};
use crate::check_whatif_exam::{chosen, judged_rule};
use crate::cli_whatif::PeakArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::after::after_day;
use ssp_core::whatif::after_report::{after_csv, after_json};
use ssp_core::whatif::days::Index;
use ssp_core::whatif::decay::NEAR;
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::measure::{LeftOut, NO_RULE};
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;

pub(crate) fn peaked(args: &PeakArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let chosen = chosen(&args.rule)?;
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, Index::Nifty, least)?;
    let listing = held.free_days();
    let mut near = listing.days;
    near.retain(|day| NEAR.contains(&day.day().days_left));
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let read = spread(folders.threads, &near, |day| {
        let date = day.day().date;
        let rule = chosen.rule.for_year(date.year());
        let rule = rule.ok_or_else(|| (date, NO_RULE.to_string()))?;
        let judged = held.judged(day).map_err(|reason| (date, reason))?;
        Ok(after_day(&chosen.rule.needs(judged), &rule))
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
    let limits = Limits::PLAN;
    let found = after_json(&days, &limits, least.numbers.redraws);
    let said = json!({
        "days": days.len(),
        "fast_days": found["fast_days"],
        "sides": found["sides"],
        "side_by_side": found["side_by_side"],
    });
    let mut report = head(folders);
    report.insert(MARKS.to_string(), json!(limits.sha256()));
    report.insert("underlying".to_string(), json!(Index::Nifty.name()));
    report.insert("rule".to_string(), judged_rule(&chosen));
    report.insert("inputs".to_string(), json!(held.inputs(&near)));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    add(&mut report, read_with(&held));
    add(&mut report, found);
    write_json(&folder.path().join("peak.json"), &report).map_err(unwritten)?;
    write(&folder, "peak.csv", &after_csv(&days))?;
    let done = folder.finish().map_err(unwritten)?;
    let mut all = serde_json::Map::new();
    all.insert("out".to_string(), json!(done.display().to_string()));
    add(&mut all, said);
    all.insert("vm_hwm_kib".to_string(), json!(peak_rss_kib()));
    Ok((COMPLETE, Value::Object(all)))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_peak.rs"]
mod tests;

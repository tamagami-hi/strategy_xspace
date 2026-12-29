use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, add, begin, head, held, read_with, unwritten};
use crate::check_whatif_exam::past_sha256;
use crate::cli_whatif::EarlyArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::early::{EarlySeen, early_seen, why_not_read};
use ssp_core::whatif::early_report::early_json;
use ssp_core::whatif::past::PastMinute;
use ssp_core::whatif::past_file::read_past;
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::spot::{Hours, MINUTE};
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::walk::Walks;
use std::collections::BTreeSet;
use time::Date;

const FEW_PAST_DAYS: &str = "few_past_days";
const STOOD_STILL: &str = "stood_still";
const NO_HOURS: &str = "no_hours";

type LeftOut = Vec<(Date, String)>;

fn open_days_of(past: Vec<PastMinute>, index: Index) -> (Vec<PastMinute>, LeftOut) {
    let (read, shut): (Vec<_>, Vec<_>) = past
        .into_iter()
        .partition(|minute| why_not_read(index, minute.date).is_none());
    let shut: BTreeSet<Date> = shut.into_iter().map(|minute| minute.date).collect();
    let named = |date: Date| Some((date, why_not_read(index, date)?.to_string()));
    (read, shut.into_iter().filter_map(named).collect())
}

pub(crate) fn early(args: &EarlyArgs, least: &Least) -> Result<(u8, Value), String> {
    let (folders, index) = (&args.folders, Index::Nifty);
    let rows = read_admin_rows(&folders.admin)?;
    let folder = begin(folders, None)?;
    let past_sha256 = past_sha256(&args.past)?;
    let past = read_past(&args.past).map_err(|error| error.to_string())?;
    let held = held(folders, &rows, index, least)?;
    let (past, shut) = open_days_of(past, index);
    let table = PastTable::of(&past);
    let known = held.known();
    let last_minute = |date: Date| {
        let hours = Hours::of(known.sessions, known.index, date)?;
        Some(((hours.close - hours.open) / MINUTE) as usize)
    };
    let walks_before = |date: Date| Walks::of(&table, date, known.trading, last_minute);
    let whole = walks_before(Date::MAX);
    let asked: Vec<usize> = (0..whole.days().len()).collect();
    let found = spread(folders.threads, &asked, |place| {
        let day = &whole.days()[*place];
        let left_out = |why: &str| (day.date, why.to_string());
        if day.stood_still() {
            return Err(left_out(STOOD_STILL));
        }
        let close = last_minute(day.date).ok_or_else(|| left_out(NO_HOURS))?;
        let before = walks_before(day.date);
        let seen = early_seen(&before, (day, whole.week_before(*place)), close);
        seen.ok_or_else(|| left_out(FEW_PAST_DAYS))
    });
    let (seen, left_out): (Vec<_>, Vec<_>) = found.into_iter().partition(Result::is_ok);
    let days = seen.len();
    let seen: Vec<EarlySeen> = seen.into_iter().flatten().flatten().collect();
    let left_out: LeftOut = left_out.into_iter().filter_map(Result::err).collect();
    let found = early_json(&seen).ok_or_else(|| {
        let why = json!(reasons(&[shut.as_slice(), &left_out].concat()));
        format!("no year of the past could be judged by the days before it: {why}")
    })?;
    let passes = found["passes"].clone();
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(index.name()));
    report.insert("past_sha256".to_string(), json!(past_sha256));
    report.insert("admin_sha256".to_string(), json!(rows.sha256));
    report.insert(
        "past".to_string(),
        json!({
            "days_read": whole.days().len(),
            "days_not_read": shut.len(),
            "not_read": reasons(&shut),
        }),
    );
    report.insert("days".to_string(), json!(days));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    add(&mut report, read_with(&held));
    add(&mut report, Value::Object(found));
    write_json(&folder.path().join("early.json"), &report).map_err(unwritten)?;
    let done = folder.finish().map_err(unwritten)?;
    let said = Map::from_iter([
        ("out".to_string(), json!(done.display().to_string())),
        ("days_not_read".to_string(), json!(shut.len())),
        ("days".to_string(), json!(days)),
        ("passes".to_string(), passes),
        ("vm_hwm_kib".to_string(), json!(peak_rss_kib())),
    ]);
    Ok((COMPLETE, Value::Object(said)))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/check_whatif/early.rs"]
mod tests;

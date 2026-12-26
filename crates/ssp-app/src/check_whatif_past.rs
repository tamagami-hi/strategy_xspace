use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{add, begin, head, unwritten};
use crate::cli_whatif::Folders;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::held::Tables;
use ssp_core::whatif::past::{PAST_SCHEMA, PastMinute};
use ssp_core::whatif::past_days::add_free_days;
use ssp_core::whatif::past_file::{Added, read_past};
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::report::reasons;

pub(crate) fn past(folders: &Folders) -> Result<(u8, Value), String> {
    let index = Index::Nifty;
    let rows = read_admin_rows(&folders.admin)?;
    let folder = begin(folders, None)?;
    let tables = Tables {
        sessions: &rows.sessions,
        rates: &rows.rates,
        holidays: &rows.holidays,
        admin_sha256: &rows.sha256,
    };
    let file = folder.path().join(format!("{}.parquet", index.name()));
    let place = (folders.candles.as_path(), index);
    let going_on = || false;
    let work: (usize, &(dyn Fn() -> bool + Sync)) = (folders.threads, &going_on);
    let found = add_free_days(&file, place, tables, |_| false, work);
    let found = found.map_err(|error| error.to_string())?;
    if found.added.is_empty() {
        let why = json!(reasons(&found.left_out));
        return Err(format!("no free day could be read: {why}"));
    }
    let held = read_past(&file).map_err(unwritten)?;
    let mut said = told(&found);
    said.insert("rows".to_string(), json!(held.len()));
    said.insert("known".to_string(), known(&held));
    let in_memory = PastTable::of(&held).bytes();
    said.insert("bytes_in_memory".to_string(), json!(in_memory));
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(index.name()));
    report.insert("schema".to_string(), json!(PAST_SCHEMA));
    report.insert("admin_sha256".to_string(), json!(rows.sha256));
    add(&mut report, Value::Object(said.clone()));
    write_json(&folder.path().join("past.json"), &report).map_err(unwritten)?;
    let done = folder.finish().map_err(unwritten)?;
    let mut all = Map::new();
    all.insert("out".to_string(), json!(done.display().to_string()));
    all.extend(said);
    all.insert("vm_hwm_kib".to_string(), json!(peak_rss_kib()));
    Ok((COMPLETE, Value::Object(all)))
}

pub(crate) fn told(found: &Added) -> Map<String, Value> {
    let mut said = Map::new();
    let days = |date: Option<&time::Date>| json!(date.map(|date| date.to_string()));
    said.insert("days".to_string(), json!(found.held));
    said.insert("added".to_string(), json!(found.added.len()));
    said.insert("first_added".to_string(), days(found.added.first()));
    said.insert("last_added".to_string(), days(found.added.last()));
    said.insert("left_out".to_string(), json!(reasons(&found.left_out)));
    said.insert("missed".to_string(), json!(found.missed));
    said.insert("made_anew".to_string(), json!(found.made_anew));
    said
}

fn known(rows: &[PastMinute]) -> Value {
    let count = |is: fn(&PastMinute) -> bool| rows.iter().filter(|row| is(row)).count();
    json!({
        "spot": count(|row| row.spot_paise.is_some()),
        "vix": count(|row| row.vix_x100.is_some()),
        "smile": count(|row| row.smile.is_some()),
        "bend": count(|row| row.smile.is_some_and(|smile| smile.bend.is_some())),
        "gap": count(|row| row.gap.is_some()),
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_past.rs"]
mod tests;

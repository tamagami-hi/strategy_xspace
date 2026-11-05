use crate::db::sweeps::TrialRow;
use crate::jobs::builder::{Tables, text};
use crate::jobs::charged::{
    BROKERAGE_ROWS, CHARGE_ROWS, LOT_SIZE_ROWS, brokerage_used, charges_used, lots_used,
};
use serde_json::{Value, json};
use ssp_core::backtest::RunSummary;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::metrics::report::UNVERIFIED_RATES;
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::json::write_json;
use ssp_core::results::summary::{SUMMARY_FILE, TrialSummary};
use ssp_core::results::table::write_table;
use ssp_core::results::view::VIEW_DIR;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const CHARGED_FILE: &str = "charged.json";

pub(crate) fn report_of(summary: &RunSummary) -> Result<Value, String> {
    let labels = &summary.metrics.labels;
    Ok(json!({
        "metrics": serde_json::to_value(&summary.metrics).map_err(text)?,
        "days_total": summary.days_total,
        "cost_rows_unverified": labels.iter().any(|label| label == UNVERIFIED_RATES),
    }))
}

pub(crate) fn counted(report: Result<Value, String>, bytes: u64) -> Result<Value, String> {
    let mut report = report?;
    report["results_bytes"] = json!(bytes);
    Ok(report)
}

pub(crate) struct Unrecorded {
    folder: PathBuf,
    kept: bool,
}

impl Unrecorded {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            kept: false,
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.folder
    }

    pub(crate) fn keep(mut self) {
        self.kept = true;
    }
}

impl Drop for Unrecorded {
    fn drop(&mut self) {
        if self.kept {
            return;
        }
        if let Err(error) = fs::remove_dir_all(&self.folder) {
            tracing::warn!("sweep: {} stayed: {error}", self.folder.display());
        }
    }
}

pub(crate) fn finish_trial(
    partial: &mut Option<PartialFolder>,
    stop: &AtomicBool,
) -> Option<Result<Unrecorded, String>> {
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    let kept = partial.take().map(PartialFolder::finish);
    let folder = kept.ok_or("the trial finished twice".to_string());
    Some(folder.and_then(|kept| kept.map(Unrecorded::new).map_err(text)))
}

pub(crate) fn keep_rows(folder: &Path, tables: &Tables) -> Result<(), String> {
    let path = folder.join(CHARGED_FILE);
    if path.exists() {
        return Ok(());
    }
    fs::create_dir_all(folder).map_err(text)?;
    let brokerage = tables.plan.as_ref().map(|(_, rows)| rows.as_slice());
    let brokerage = brokerage.unwrap_or_default();
    let every = |ids: &mut dyn Iterator<Item = i64>| ids.collect::<BTreeSet<i64>>();
    let rows = json!({
        CHARGE_ROWS: charges_used(&tables.charges, &every(&mut tables.charges.iter().map(|row| row.id)))?,
        BROKERAGE_ROWS: brokerage_used(brokerage, &every(&mut brokerage.iter().map(|row| row.id)))?,
        LOT_SIZE_ROWS: lots_used(&tables.lot_sizes, &every(&mut tables.lot_sizes.iter().map(|row| row.id)))?,
    });
    write_json(&path, &rows).map_err(text)
}

fn summary_rows(rows: &[TrialRow]) -> Vec<TrialSummary> {
    let done = rows.iter().filter(|row| row.status == "done");
    let line = |row: &TrialRow| {
        let json_of = |value: Option<&Value>| value.unwrap_or(&Value::Null).to_string();
        TrialSummary {
            run_id: row.id.to_string(),
            trial_index: row.trial_index,
            is_oos: row.is_oos,
            window_index: row.window_index,
            parameters: json_of(row.parameters.as_ref().map(|parameters| &parameters.0)),
            metrics: json_of(row.metrics.as_ref().map(|metrics| &metrics.0)),
        }
    };
    done.map(line).collect()
}

pub(crate) fn write_summary(folder: &Path, rows: &[TrialRow]) -> Result<(), String> {
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    fs::create_dir_all(&view).map_err(text)?;
    let lines = summary_rows(rows);
    write_table(&folder.join(SUMMARY_FILE), &lines).map_err(text)?;
    write_table(&view.join(SUMMARY_FILE), &lines).map_err(text)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/sweep_files.rs"]
mod tests;

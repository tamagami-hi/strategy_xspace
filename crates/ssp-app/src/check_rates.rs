use crate::admin_rows::read_admin_rows;
use crate::check::{COMPLETE, REFUSED};
use crate::cli_rates::RatesArgs;
use serde_json::{Value, json};
use ssp_core::rates::files::read;
use ssp_core::rates::plan::{Plan, plan};
use std::io::Write;

pub const FINDINGS: u8 = 3;

pub fn findings(planned: &Plan) -> bool {
    !planned.enter.is_empty()
        || !planned.disagreements.is_empty()
        || planned
            .undated
            .iter()
            .any(|undated| undated.resolved_by.is_none())
}

pub fn check_rates(args: &RatesArgs) -> (u8, Value) {
    let folder = args.rates.display().to_string();
    let admin = args.admin.display().to_string();
    let rows = match read_admin_rows(&args.admin) {
        Ok(rows) => rows.rates,
        Err(error) => {
            let report = json!({ "rates": folder, "admin": admin, "refused": error });
            return (REFUSED, report);
        }
    };
    let read = match read(&args.rates) {
        Ok(read) => read,
        Err(refusal) => {
            let report = json!({ "rates": folder, "admin": admin, "refused": refusal.to_string() });
            return (REFUSED, report);
        }
    };
    let planned = plan(&rows, &read.files);
    let code = if findings(&planned) {
        FINDINGS
    } else {
        COMPLETE
    };
    let newest = read
        .files
        .observations
        .iter()
        .max_by_key(|seen| (seen.week_ended, seen.fetched_at));
    let report = json!({
        "rates": folder,
        "admin": admin,
        "sha256": read.digests,
        "changes": read.files.changes.len(),
        "observations": read.files.observations.len(),
        "newest_observation": newest,
        "rows": rows.len(),
        "plan": planned,
    });
    (code, report)
}

pub fn run_rates(args: &RatesArgs, out: &mut impl Write) -> u8 {
    let (code, report) = check_rates(args);
    let written = serde_json::to_writer_pretty(&mut *out, &report)
        .map_err(std::io::Error::from)
        .and_then(|()| writeln!(out));
    if let Err(error) = written {
        tracing::error!("check rates: the report could not be written: {error}");
        return REFUSED;
    }
    code
}

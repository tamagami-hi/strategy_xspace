use crate::check_whatif_past::told;
use crate::db::tables;
use crate::jobs::market::MarketInputs;
use crate::replay::whatif::installed::{NotInstalled, Rows, WhatIf};
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::tables::HolidayRow;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::held::Tables;
use ssp_core::whatif::past_days::add_free_days;
use ssp_core::whatif::past_file::past_folder;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const ONE_THREAD: usize = 1;
const NO_ADMIN_FILE: &str = "";

pub async fn add(
    pool: &PgPool,
    root: &Path,
    inputs: &MarketInputs,
    stop: &Arc<AtomicBool>,
) -> Value {
    let holidays = match tables::holidays(pool).await {
        Ok(holidays) => holidays,
        Err(error) => return failed(format!("the admin rows were not read: {error}")),
    };
    let (root, inputs, stop) = (root.to_path_buf(), inputs.clone(), stop.clone());
    let work = move || write(&root, &inputs, &holidays, &stop);
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|error| failed(error.to_string()))
}

pub fn are_new(told: &Value) -> bool {
    let added = told["added"].as_u64().unwrap_or_default();
    let made_anew = told["made_anew"].as_array().map_or(0, Vec::len);
    added > 0 || made_anew > 0
}

pub async fn lent_to(what_if: &WhatIf, pool: &PgPool) -> Value {
    let read = match Rows::read(pool).await {
        Ok(rows) => what_if.read_again(rows).await,
        Err(error) => Err(NotInstalled::NoRule(error.to_string())),
    };
    let Err(error) = read else {
        return json!({ "read": true });
    };
    tracing::warn!("market_scan: what if keeps the past's minutes it had: {error}");
    json!({ "error": error.to_string() })
}

fn failed(error: String) -> Value {
    tracing::warn!("market_scan: the past's minutes were not written: {error}");
    json!({ "error": error })
}

pub fn write(
    root: &Path,
    inputs: &MarketInputs,
    holidays: &[HolidayRow],
    stop: &AtomicBool,
) -> Value {
    let tables = Tables {
        sessions: &inputs.sessions,
        rates: &inputs.rates,
        holidays,
        admin_sha256: NO_ADMIN_FILE,
    };
    let folder = past_folder(&inputs.data, Index::Nifty);
    let again = |date| inputs.again.is_some_and(|span| span.holds(date));
    let stopped = || stop.load(Ordering::Relaxed);
    let place = (root, Index::Nifty);
    match add_free_days(&folder, place, tables, again, (ONE_THREAD, &stopped)) {
        Err(error) => failed(error.to_string()),
        Ok(found) => {
            tracing::info!(
                "market_scan: the past's minutes hold {} days, {} of them new",
                found.held,
                found.added.len()
            );
            Value::Object(told(&found))
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/past_minutes.rs"]
mod tests;

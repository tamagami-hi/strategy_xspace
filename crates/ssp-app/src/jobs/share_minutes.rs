use crate::check_whatif_shares::{TOLD, given_in};
use crate::db::tables;
use crate::jobs::market::MarketInputs;
use crate::replay::whatif::installed::WhatIf;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use ssp_core::results::json::write_json;
use ssp_core::tables::HolidayRow;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::held::Tables;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::share_table::{SharesAdded, add_share_days, shares_folder};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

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
    told["days_added"].as_u64().unwrap_or_default() > 0
}

pub async fn sizes(what_if: &WhatIf) -> Value {
    let desk = what_if.desk().await.ok();
    let shares = desk
        .as_ref()
        .and_then(|desk| desk.installed.shares.as_ref());
    let sizes = shares.into_iter().flat_map(|shares| shares.sizes());
    let told = sizes.map(|(name, [before, lately])| {
        let told = json!({"before": before, "lately": lately, "times": lately / before});
        (name.to_string(), told)
    });
    Value::Object(told.collect::<Map<String, Value>>())
}

fn failed(error: String) -> Value {
    tracing::warn!("market_scan: the shares' minutes were not written: {error}");
    json!({ "error": error })
}

fn added(
    root: &Path,
    folder: &Path,
    (inputs, holidays): (&MarketInputs, &[HolidayRow]),
    stop: &AtomicBool,
) -> Result<SharesAdded, String> {
    let (lists, names) = given_in(folder)?;
    let tables = Tables {
        sessions: &inputs.sessions,
        rates: &inputs.rates,
        holidays,
        admin_sha256: NO_ADMIN_FILE,
    };
    let stopped = || stop.load(Ordering::Relaxed);
    let place = (root, Index::Nifty);
    let found = add_share_days(folder, place, tables, (&lists, &names), &stopped);
    found.map_err(|error| error.to_string())
}

pub fn write(
    root: &Path,
    inputs: &MarketInputs,
    holidays: &[HolidayRow],
    stop: &AtomicBool,
) -> Value {
    let folder = shares_folder(&inputs.data);
    if !folder.is_dir() {
        return Value::Null;
    }
    let found = match added(root, &folder, (inputs, holidays), stop) {
        Err(error) => return failed(error),
        Ok(found) => found,
    };
    let days: usize = found.added.values().map(Vec::len).sum();
    let last_day = found.last_day.map(|date| date.to_string());
    if days > 0 {
        let told = json!({"movers": found.movers, "last_day": last_day});
        if let Err(error) = write_json(&folder.join(TOLD), &told) {
            return failed(error.to_string());
        }
    }
    let of = |(mover, added): (&String, &Vec<Date>)| (mover.clone(), json!(added.len()));
    tracing::info!("market_scan: the shares' minutes gained {days} days of a share");
    json!({
        "days_added": days,
        "each": found.added.iter().map(of).collect::<Map<String, Value>>(),
        "last_day": last_day,
        "left_out": reasons(&found.left_out),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/share_minutes.rs"]
mod tests;

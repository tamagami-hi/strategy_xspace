use crate::jobs::market::MarketInputs;
use crate::replay::whatif::installed::{Installed, Rows, WhatIf};
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::whatif::measure::LeftOut;
use ssp_core::whatif::played::PlayedDay;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::watch::{Under, Watched, chain_sha256, is_watched, watched};
use ssp_core::whatif::watch_file::{read_watched, watch_file, write_watched};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

const LAST_PRICES: [Column; 1] = [Column::Price(PriceField::Ltp)];
const NO_CHAIN: &str = "no_option_prices";
const NO_EXPIRY: &str = "no_expiry";
const NO_RULE: &str = "no_rule";

pub async fn add(
    pool: &PgPool,
    what_if: &WhatIf,
    inputs: &MarketInputs,
    stop: &Arc<AtomicBool>,
) -> Value {
    let Some(desk) = what_if.desk().await else {
        return Value::Null;
    };
    let rows = match Rows::read(pool).await {
        Ok(rows) => rows,
        Err(error) => return failed(format!("the admin rows were not read: {error}")),
    };
    let (data, stop) = (inputs.data.clone(), stop.clone());
    let work = move || write(&data, (&desk.installed, &rows), &stop);
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|error| failed(error.to_string()))
}

fn failed(error: String) -> Value {
    tracing::warn!("market_scan: what if was not held against the new days: {error}");
    json!({ "error": error })
}

#[derive(Debug, Default)]
struct Held {
    days: usize,
    added: Vec<Date>,
    left_out: LeftOut,
    written_again: Vec<Date>,
}

pub fn write(data: &Path, of: (&Installed, &Rows), stop: &AtomicBool) -> Value {
    let days = |dates: &[Date]| -> Vec<String> { dates.iter().map(Date::to_string).collect() };
    match held(data, of, stop) {
        Err(error) => failed(error),
        Ok(held) => {
            tracing::info!(
                "market_scan: what if was held against {} days, {} of them new",
                held.days,
                held.added.len()
            );
            json!({
                "version": of.0.version(),
                "days": held.days,
                "added": days(&held.added),
                "left_out": reasons(&held.left_out),
                "written_again": days(&held.written_again),
            })
        }
    }
}

fn held(
    data: &Path,
    (installed, rows): (&Installed, &Rows),
    stop: &AtomicBool,
) -> Result<Held, String> {
    let path = watch_file(data, installed.ground.index());
    let named = |error: String| format!("{}: {error}", path.display());
    let mut all = read_watched(&path).map_err(|error| named(error.to_string()))?;
    let version = installed.version();
    let its = all.iter().filter(|row| row.under.version == version);
    let counted: BTreeMap<Date, String> = its
        .map(|row| (row.date, row.under.sha256.clone()))
        .collect();
    let ground = installed.as_it_stands(rows)?;
    let open = |date: &&Date| is_watched(**date) && installed.refuses(&ground, **date).is_none();
    let mut found = Held {
        days: counted.len(),
        ..Held::default()
    };
    for date in ground.chain_days().iter().filter(open) {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let sha256 = chain_sha256(&installed.candles, ground.index(), *date);
        let sha256 = sha256.map_err(|error| format!("the prices of {date}: {error}"))?;
        if let Some(then) = counted.get(date) {
            if *then != sha256 {
                found.written_again.push(*date);
            }
            continue;
        }
        match one_day((installed, rows), *date, (&version, sha256)) {
            Err(why) => found.left_out.push((*date, why)),
            Ok(day) => {
                all.extend(day);
                all.sort_by_key(|row| (row.date, row.start));
                write_watched(&path, &all).map_err(|error| error.to_string())?;
                found.added.push(*date);
                found.days += 1;
            }
        }
    }
    Ok(found)
}

fn one_day(
    (installed, rows): (&Installed, &Rows),
    date: Date,
    (version, sha256): (&str, String),
) -> Result<Vec<Watched>, String> {
    let index = installed.ground.index();
    let underlying = Underlying::from_name(index.name()).ok_or(NO_RULE)?;
    let read = CandleReplayDay::open_index_read(&installed.candles, underlying, date, &LAST_PRICES);
    let (day, chain) = read.map_err(|error| error.to_string())?;
    let chain = chain.ok_or(NO_CHAIN)?.day;
    let expiry = PlayedDay::expiry(&day).ok_or(NO_EXPIRY)?;
    let start = installed.start(rows, date, expiry);
    let start = start.map_err(|why| why.name().to_string())?;
    let dialled = installed.rule.for_day(date).ok_or(NO_RULE)?;
    let under = Under {
        version: version.to_string(),
        source: chain.header.source,
        sha256,
    };
    let found = watched(
        (&day, &chain.reading.frames),
        &start,
        (index, &dialled),
        &under,
    );
    found.map_err(|why| why.name().to_string())
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/watched_days.rs"]
mod tests;

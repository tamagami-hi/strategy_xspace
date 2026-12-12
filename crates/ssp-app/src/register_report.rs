use crate::admin_rows::AdminRows;
use crate::jobs::market::{self, MarketInputs, days_without_a_row};
use serde::Serialize;
use serde_json::Value;
use ssp_core::archive::check::{ErrorReport, IgnoredReport};
use ssp_core::archive::layout::{Underlying, list_chain_days};
use ssp_core::calendar::days::index_days;
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::catalogue::object::Catalogue;
use ssp_core::registry::candle_keys::candle_source;
use ssp_core::registry::candles::CandleRegistration;
use ssp_core::registry::market::{MarketRow, market_file};
use ssp_core::registry::register::source_of;
use ssp_core::registry::table::Registry;
use ssp_core::results::table::read_table;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Serialize)]
pub struct Report {
    pub archive: String,
    pub registry: String,
    pub version: &'static str,
    pub indices_found: bool,
    pub registered: Registered,
    pub already_registered: u64,
    pub registered_source_days: Vec<SourceDayReport>,
    pub refused: Vec<RefusedReport>,
    pub unclassified: Vec<SourceDayReport>,
    pub ignored: Vec<IgnoredReport>,
    pub log: Option<LogReport>,
    pub ids: Option<IdsReport>,
    pub rebuild: Option<RebuildReport>,
    pub candles: Option<CandleReport>,
    pub market: Option<MarketReport>,
    pub catalogue: Option<Catalogue>,
    pub timing: Timing,
    pub peak_rss_kib: Option<u64>,
}

#[derive(Debug, Default, Serialize)]
pub struct Registered {
    pub dates: u64,
    pub source_days: u64,
    pub new_keys: u64,
}

#[derive(Debug, Serialize)]
pub struct RefusedReport {
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underlying: Option<String>,
    pub date: String,
    pub error: ErrorReport,
}

#[derive(Debug, Serialize)]
pub struct SourceDayReport {
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underlying: Option<String>,
    pub date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underlyings: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct CandleReport {
    pub root: String,
    pub root_found: bool,
    pub dates: u64,
    pub source_days: u64,
    pub new_keys: u64,
    pub already_registered: u64,
    pub refused: Vec<RefusedReport>,
    pub left_out: Vec<LeftOutReport>,
    pub skipped: BTreeMap<&'static str, u64>,
    pub unreadable: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct LeftOutReport {
    pub source: String,
    pub reason: String,
    pub days: u64,
    pub first_date: String,
    pub last_date: String,
}

pub fn candle_report(root: &Path, registration: &CandleRegistration) -> CandleReport {
    let refused = registration.refused.iter().map(|day| RefusedReport {
        source: candle_source(&day.place),
        underlying: None,
        date: day.place.date.to_string(),
        error: ErrorReport {
            kind: day.error.kind(),
            detail: day.error.to_string(),
        },
    });
    let left_out = registration
        .left_out
        .iter()
        .map(|(source, left)| LeftOutReport {
            source: source.clone(),
            reason: left.reason.clone(),
            days: left.days,
            first_date: left.first.to_string(),
            last_date: left.last.to_string(),
        });
    let skipped = registration.skipped.iter();
    let unreadable = registration.unreadable.iter();
    CandleReport {
        root: root.display().to_string(),
        root_found: registration.root_found,
        dates: registration.dates,
        source_days: registration.source_days,
        new_keys: registration.new_keys,
        already_registered: registration.already_registered,
        refused: refused.collect(),
        left_out: left_out.collect(),
        skipped: skipped.map(|(skip, count)| (skip.name(), *count)).collect(),
        unreadable: unreadable.map(|path| path.display().to_string()).collect(),
    }
}

#[derive(Debug, Serialize)]
pub struct LogReport {
    pub file: String,
    pub bytes: u64,
    pub created_unix_ms: u64,
    pub truncated_bytes: u64,
    pub records: Records,
}

#[derive(Debug, Serialize)]
pub struct Records {
    pub key: u64,
    pub day: u64,
    pub attribute: u64,
}

#[derive(Debug, Serialize)]
pub struct IdsReport {
    pub total: u32,
    pub groups: Vec<GroupReport>,
}

#[derive(Debug, Serialize)]
pub struct GroupReport {
    pub underlying: String,
    pub kind: &'static str,
    pub ids: u64,
    pub first_id: u32,
    pub last_id: u32,
    pub first_key: String,
    pub last_key: String,
    pub first_day_seen: Option<String>,
    pub last_day_seen: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RebuildReport {
    pub reproduced: bool,
    pub source_days: u64,
    pub keys: u64,
    pub withdrawn: u64,
    pub difference: Option<DifferenceReport>,
    pub ms: f64,
}

#[derive(Debug, Serialize)]
pub struct DifferenceReport {
    pub date: Option<String>,
    pub source: Option<String>,
    pub detail: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Timing {
    pub register_ms: f64,
    pub rebuild_ms: f64,
    pub wall_ms: f64,
}

#[derive(Debug, Serialize)]
pub struct MarketReport {
    pub data: String,
    pub written: Value,
    pub files: Vec<MarketFile>,
    pub days_without_a_row: usize,
}

#[derive(Debug, Serialize)]
pub struct MarketFile {
    pub underlying: String,
    pub registered_days: u64,
    pub rows: Option<u64>,
}

pub fn market_report(
    archive: &Path,
    registry: &Registry,
    data: &Path,
    rows: &AdminRows,
) -> Result<MarketReport, String> {
    let inputs = MarketInputs {
        data: data.to_path_buf(),
        sessions: rows.sessions.clone(),
        rates: rows.rates.clone(),
        again: None,
    };
    let days = days_without_a_row(archive, registry, &inputs, &[])?;
    let written = market::write(archive, &inputs, &days, &AtomicBool::new(false));
    let listing = list_chain_days(archive, None)
        .map_err(|error| format!("could not list {}: {error}", archive.display()))?;
    let mut registered: BTreeMap<Underlying, u64> = BTreeMap::new();
    for day in &listing.days {
        if registry.is_registered(day.date, &source_of(day.underlying)) {
            *registered.entry(day.underlying).or_default() += 1;
        }
    }
    let files = registered
        .into_iter()
        .map(|(underlying, registered_days)| MarketFile {
            underlying: underlying.name().to_string(),
            registered_days,
            rows: read_table::<MarketRow>(&market_file(data, underlying))
                .ok()
                .map(|rows| rows.len() as u64),
        })
        .collect();
    Ok(MarketReport {
        data: data.display().to_string(),
        written,
        files,
        days_without_a_row: days_without_a_row(archive, registry, &inputs, &[])?.len(),
    })
}

pub fn catalogue_report(
    archive: &Path,
    registry: &Registry,
    rows: &AdminRows,
    as_of_ts: u64,
) -> Result<Catalogue, String> {
    let days = index_days(archive)
        .map_err(|error| format!("could not list {}: {error}", archive.display()))?;
    let inputs = Inputs {
        days: &days,
        registry,
        lot_sizes: &rows.lot_sizes,
        charges: &rows.charges,
        sessions: &rows.sessions,
    };
    Ok(build_catalogue(&inputs, &Query::default(), as_of_ts))
}

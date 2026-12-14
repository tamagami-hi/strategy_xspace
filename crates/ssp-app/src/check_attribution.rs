use crate::check_run::Given;
use crate::check_run_report::Refused;
use serde::Serialize;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::exposure::attribution::{Attributed, Attribution, Given as Read};
use ssp_core::exposure::day::Market;
use ssp_core::exposure::minutes::MinuteBasis;
use ssp_core::exposure::rows::AttributionRow;
use ssp_core::exposure::step::ViewPart;
use ssp_core::exposure::stored::StoredView;
use ssp_core::exposure::walk::walk;
use ssp_core::results::view::VIEW_DIR;
use ssp_core::store::day_source::{StoreAccess, StoredSources};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

pub const STEPS: [u64; 3] = [60, 300, 900];
const BASE: &str = "base";

#[derive(Debug, Serialize)]
pub struct AttributionCheck {
    pub days_opened: usize,
    pub read_ms: f64,
    pub ms_per_day: Option<f64>,
    pub steps: Vec<StepReport>,
}

#[derive(Debug, Serialize)]
pub struct StepReport {
    pub step_seconds: u64,
    pub days_read: u32,
    pub unknown: BTreeMap<String, u32>,
    pub by_dte: Vec<DteReport>,
}

#[derive(Debug, Default, Serialize)]
pub struct DteReport {
    pub dte: Option<i16>,
    pub days: u32,
    pub sum_abs_gross: i64,
    pub sum_abs_residual: i64,
    pub sum_abs_unread: i64,
    pub residual_share: Option<f64>,
    pub reads: i64,
    pub reads_unknown: i64,
}

fn folded(rows: &[(&AttributionRow, Option<i16>)], dte: Option<i16>) -> DteReport {
    let mut report = DteReport {
        dte,
        ..DteReport::default()
    };
    for (row, _) in rows.iter().filter(|(_, found)| *found == dte) {
        report.days += 1;
        report.sum_abs_gross += row.gross_pnl.unwrap_or(0).abs();
        report.sum_abs_residual += row.residual.unwrap_or(0).abs();
        report.sum_abs_unread += row.unread.unwrap_or(0).abs();
        report.reads += i64::from(row.reads);
        report.reads_unknown += i64::from(row.reads_unknown);
    }
    report.residual_share = (report.sum_abs_gross > 0)
        .then(|| report.sum_abs_residual as f64 / report.sum_abs_gross as f64);
    report
}

fn step_report(step: u64, attributed: &Attributed, stored: &StoredView) -> StepReport {
    let dte_of = |row: &AttributionRow| {
        stored
            .days
            .iter()
            .find(|day| day.day.date == row.date)
            .and_then(|day| day.day.dte_nearest)
    };
    let (known, unknown): (Vec<_>, Vec<_>) = attributed
        .rows
        .iter()
        .partition(|row| row.unknown.is_none());
    let mut reasons = BTreeMap::new();
    for why in unknown.iter().filter_map(|row| row.unknown.clone()) {
        *reasons.entry(why).or_insert(0) += 1;
    }
    let rows: Vec<_> = known.iter().map(|row| (*row, dte_of(row))).collect();
    let mut dtes: Vec<Option<i16>> = rows.iter().map(|(_, dte)| *dte).collect();
    dtes.sort_unstable();
    dtes.dedup();
    StepReport {
        step_seconds: step,
        days_read: known.len() as u32,
        unknown: reasons,
        by_dte: dtes.into_iter().map(|dte| folded(&rows, dte)).collect(),
    }
}

fn millis(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 1e6).round() / 1e3
}

pub fn read_steps(
    given: &Given,
    archive: &Path,
    store: Option<&StoreAccess>,
    folder: &Path,
) -> Result<AttributionCheck, Refused> {
    let refused = |error: String| Refused::other("attribution", error);
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    let stored = StoredView::read(folder, &view).map_err(|error| refused(error.to_string()))?;
    let rows = &given.rows;
    let mut parts: Vec<Attribution<'_>> = STEPS
        .iter()
        .map(|step| {
            Attribution::new(Read {
                view: BASE,
                kind: stored.kind,
                trades: &stored.trades,
                days: &stored.days,
                market: Market {
                    exchange: stored.exchange,
                    rates: &rows.rates,
                    sessions: &rows.sessions,
                    step_seconds: *step,
                },
                minutes: MinuteBasis::default(),
            })
        })
        .collect();
    let dates = parts.first().map_or_else(Vec::new, ViewPart::dates);
    let days_opened = dates.len();
    let started = Instant::now();
    let stop = AtomicBool::new(false);
    let walked = match store {
        None => {
            let source = stored.sources(archive);
            walk(source, dates, parts.as_mut_slice(), &mut |_, _| {}, &stop)
        }
        Some(store) => {
            let source = StoredSources {
                sources: stored.sources(archive),
                store: store.clone(),
            };
            walk(source, dates, parts.as_mut_slice(), &mut |_, _| {}, &stop)
        }
    };
    walked.map_err(|error| refused(error.to_string()))?;
    let read_ms = millis(started);
    let steps = STEPS
        .iter()
        .zip(parts)
        .map(|(step, part)| step_report(*step, &part.finish(), &stored))
        .collect();
    Ok(AttributionCheck {
        days_opened,
        read_ms,
        ms_per_day: (days_opened > 0).then(|| read_ms / days_opened as f64),
        steps,
    })
}

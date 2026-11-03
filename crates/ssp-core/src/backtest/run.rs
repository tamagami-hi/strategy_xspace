use super::days::{Simulated, simulate};
use super::input::{Progress, RunError, RunFields, RunInput, RunSummary};
use super::record::RunRecord;
use super::session::traded_underlying;
use super::write::write_run;
use crate::adjust::view::{Adjusted, Run, Stored, adjust, base_settings};
use crate::catalogue::object::Catalogue;
use crate::costs::charges::Tables;
use crate::metrics::report::OPTIMISTIC_FILLS;
use crate::results::ResultsError;
use crate::results::daily::DayStatus;
use crate::spec::document::{Document, StrategyType};
use crate::spec::issue::{Code, Issue, Pointer};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::series::{DataMode, check_run};
use crate::spec::underlying::{check_underlying, listed, reasons};
use crate::spec::validate::semantics;
use crate::tables::InstrumentKind;
use std::sync::atomic::AtomicBool;

pub fn run(
    input: &RunInput<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let document = refuse(input)?;
    let simulated = simulate(input, &document, None, progress, stop)?;
    let mut base = base_view(input, &document, &simulated)?;
    if input.fields.fill_model.optimistic() {
        base.metrics.labels.push(OPTIMISTIC_FILLS.to_string());
    }
    let record = record(input, &document, &simulated)?;
    write_run(input.folder, &simulated, &record, &base)?;
    Ok(RunSummary {
        days_total: record.days_total,
        days_traded: record.days_traded,
        left_out: simulated.left_out,
        metrics: base.metrics,
        rows: simulated.rows,
        unknown_charges: simulated.unknown_charges,
    })
}

fn range_text(from: Option<&str>, to: Option<&str>, untrusted: bool) -> String {
    let days = if untrusted { "with" } else { "without" };
    format!(
        "{} to {}, {days} untrusted days",
        from.unwrap_or("the first day"),
        to.unwrap_or("the last day")
    )
}

fn check_catalogue(fields: &RunFields, catalogue: &Catalogue) -> Result<(), RunError> {
    let (from, to) = (fields.date_from.to_string(), fields.date_to.to_string());
    let built = catalogue
        .range
        .as_ref()
        .map(|range| (range.from.as_deref(), range.to.as_deref()));
    let asked = (Some(from.as_str()), Some(to.as_str()));
    if built == Some(asked) && catalogue.include_untrusted_days == fields.include_untrusted_days {
        return Ok(());
    }
    let (found_from, found_to) = built.unwrap_or((None, None));
    Err(RunError::CatalogueRange {
        asked: range_text(asked.0, asked.1, fields.include_untrusted_days),
        found: range_text(found_from, found_to, catalogue.include_untrusted_days),
    })
}

fn refuse(input: &RunInput<'_>) -> Result<Document, RunError> {
    let fields = &input.fields;
    check_catalogue(fields, input.catalogue)?;
    let given = input.document;
    let Some(document) = resolve(given, &defaults(&given.parameters)) else {
        let path = Pointer::root().key("parameters");
        let issue = Issue::new(
            Code::ParamType,
            &path,
            "a parameter's value does not fit its use",
        );
        return Err(RunError::Invalid(vec![issue]));
    };
    let mut issues = semantics(&document);
    issues.extend(check_run(&document, fields.data_mode, fields.bar_timeframe));
    let entry = listed(&document, input.catalogue);
    if entry.is_none() {
        issues.extend(check_underlying(&document, input.catalogue));
    }
    issues.retain(|issue| !issue.is_warning());
    if !issues.is_empty() {
        return Err(RunError::Invalid(issues));
    }
    let unbuilt = document.legs.iter().find_map(|leg| match leg.instrument {
        crate::spec::document::Instrument::Option { .. } => None,
        crate::spec::document::Instrument::Future { slot } => Some(format!(
            "the {} future leg waits on B4 matrix execution",
            slot.name()
        )),
        crate::spec::document::Instrument::Equity => {
            Some("an equity leg waits on B4 matrix execution".to_string())
        }
    });
    if let Some(message) = unbuilt {
        return Err(RunError::Unsupported(message));
    }
    if fields.data_mode != DataMode::PerSecond {
        return Err(RunError::Unsupported(format!(
            "an {} run waits on tickvault's candle files (BAR-4)",
            fields.data_mode.name()
        )));
    }
    fields.fill_model.per_second()?;
    let held = entry
        .map(|entry| reasons(&document, entry))
        .unwrap_or_default();
    if !held.is_empty() {
        return Err(RunError::NotBacktestable(held));
    }
    Ok(document)
}

fn base_view(
    input: &RunInput<'_>,
    document: &Document,
    simulated: &Simulated,
) -> Result<Adjusted, RunError> {
    let (_, exchange) = traded_underlying(document)?;
    let run = Run {
        exchange,
        kind: InstrumentKind::IndexOption,
        tables: Tables {
            charges: input.tables.charges,
            plan: input.brokerage,
        },
        unverified_rates: simulated.unverified_rates,
        capital_paise: input.fields.capital_paise,
        risk_free_rates: Vec::new(),
        strategy: input.strategy.clone(),
    };
    let stored = Stored {
        fills: &simulated.fills,
        trades: &simulated.trades,
        days: &simulated.days,
    };
    let mut settings = base_settings(document);
    if document.strategy_type != StrategyType::Intraday {
        settings.vix = None;
        settings.dte = None;
        settings.weekdays = None;
        settings.excluded_dates = None;
        settings.regimes = None;
    }
    Ok(adjust(&stored, &settings, &run))
}

fn record(
    input: &RunInput<'_>,
    document: &Document,
    simulated: &Simulated,
) -> Result<RunRecord, RunError> {
    let (underlying, exchange) = traded_underlying(document)?;
    let fields = &input.fields;
    let days_traded = simulated
        .days
        .iter()
        .filter(|day| day.status == DayStatus::Traded)
        .count() as u32;
    Ok(RunRecord {
        strategy: input.strategy.clone(),
        document: serde_json::to_value(document).map_err(ResultsError::from)?,
        underlying: underlying.name().to_string(),
        exchange: exchange.name().to_string(),
        date_from: fields.date_from,
        date_to: fields.date_to,
        data_mode: fields.data_mode.name().to_string(),
        bar_timeframe: fields
            .bar_timeframe
            .map(|timeframe| timeframe.name().to_string()),
        fill_model: fields.fill_model.name().to_string(),
        capital_paise: fields.capital_paise,
        include_untrusted_days: fields.include_untrusted_days,
        brokerage_plan: input.brokerage.map(|plan| plan.name.to_string()),
        days_total: simulated.days.len() as u32,
        days_traded,
        left_out: simulated.left_out.clone(),
        rows: simulated.rows.clone(),
        unknown_charges: simulated.unknown_charges.clone(),
        ssp_core_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/run.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/instrument_refusal.rs"]
mod instrument_tests;

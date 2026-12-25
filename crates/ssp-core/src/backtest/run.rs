use super::days::{Simulated, simulate};
use super::input::{
    Accepted, Extras, Progress, RunError, RunFields, RunInput, RunSummary, archive_days,
    refused_candles,
};
use super::left_out::{LeftOutCycle, left_out_cycles};
use super::record::{RunRecord, crosses_after_gaps, held_decisions, trade_session_dte};
use super::scaled_days::{scale_labels, scaled_days};
use super::session::exchange;
use super::splits::{rows_of, split_labels};
use super::stood_in::{StoodIn, stand_in_labels, stand_ins_of};
use super::write::write_run;
use crate::adjust::counted::CountedOn;
use crate::adjust::filters::without_day_filters;
use crate::adjust::view::{Adjusted, Run, Stored, adjust_counted, run_settings};
use crate::catalogue::object::Catalogue;
use crate::clock::unix_second;
use crate::costs::charges::Tables;
use crate::metrics::positions::Books;
use crate::metrics::report::{DTE_NOT_APPLIED, OPTIMISTIC_FILLS};
use crate::results::ResultsError;
use crate::results::daily::DayStatus;
use crate::results::events::Event;
use crate::results::floors::SaleFloors;
use crate::results::settings::{Settings, SpecialSessions};
use crate::results::view::RateUsed;
use crate::sim::cycle::Cycle;
use crate::spec::document::{Document, DteBasis, StrategyType};
use crate::spec::issue::{Code, Issue, Pointer};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::series::{DataMode, check_run};
use crate::spec::underlying::{check_underlying, listed, reasons};
use crate::spec::validate::{dte_has_no_expiry, semantics};
use crate::tables::RiskFreeRateRow;
use serde_json::json;
use std::sync::atomic::AtomicBool;
use time::{Date, Time};

pub fn run(
    input: &RunInput<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    run_with(input, &Extras::default(), progress, stop)
}

pub fn run_with(
    input: &RunInput<'_>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let document = refuse(input, extras.accepted)?;
    let stood = StoodIn::of(input, &document);
    let input = &StoodIn::over(stood.as_ref(), input);
    let applied = applied(&document);
    let rates = extras.risk_free_rates;
    let mut simulated = simulate(input, &applied, None, extras, progress, stop)?;
    let mut base = labelled_view(input, &document, &applied, rates, &mut simulated)?;
    base.metrics
        .labels
        .extend(stand_in_labels(input, &document));
    let record = record(input, &document, &simulated)?;
    write_run(input.folder, &simulated, &record, &base)?;
    Ok(RunSummary {
        archive_days: archive_days(input.store.is_some(), &simulated.days),
        days_total: record.days_total,
        days_traded: record.days_traded,
        refused_candles: refused_candles(&simulated.left_out),
        left_out: simulated.left_out,
        metrics: base.metrics,
        rows: simulated.rows,
        unknown_charges: simulated.unknown_charges,
        largest_day: simulated.largest_day,
        days_opened_cold: simulated.days_opened_cold,
    })
}

pub fn run_labels(optimistic: bool, document: &Document) -> Vec<String> {
    let optimistic = optimistic.then_some(OPTIMISTIC_FILLS);
    let dte = dte_has_no_expiry(document).then_some(DTE_NOT_APPLIED);
    optimistic
        .into_iter()
        .chain(dte)
        .map(str::to_string)
        .collect()
}

pub fn applied(document: &Document) -> Document {
    let mut applied = document.clone();
    if dte_has_no_expiry(document) {
        applied.filters.dte = None;
    }
    applied
}

pub(super) fn labelled_view(
    input: &RunInput<'_>,
    document: &Document,
    applied: &Document,
    rates: &[RiskFreeRateRow],
    simulated: &mut Simulated,
) -> Result<Adjusted, RunError> {
    simulated.leave_out_cycles();
    simulated.count_kept_charges(&left_out_of(simulated, document));
    let mut base = base_view(input, applied, rates, simulated)?;
    base.metrics
        .labels
        .extend(run_labels(input.fields.optimistic(), document));
    let splits = rows_of(document, input.catalogue);
    let first = input.fields.date_from;
    let labels = split_labels(&splits, &simulated.left_out, first);
    base.metrics.labels.extend(labels);
    let scales = scaled_days(&simulated.share_scales);
    base.metrics.labels.extend(scale_labels(&splits, &scales));
    let opening = not_applied_events(document, input.fields.date_from);
    simulated.events.splice(0..0, opening);
    Ok(base)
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

pub fn not_applied_events(document: &Document, date: Date) -> Vec<Event> {
    dte_has_no_expiry(document)
        .then(|| dte_event(date))
        .into_iter()
        .collect()
}

fn dte_event(date: Date) -> Event {
    Event {
        ts: (unix_second(date, Time::MIDNIGHT) * 1000) as i64,
        date,
        kind: "filter_not_applied".to_string(),
        leg: None,
        key: None,
        detail: json!({ "filter": "dte", "reason": "an equity has no expiry" }).to_string(),
    }
}

pub(super) fn refuse(input: &RunInput<'_>, accepted: Accepted) -> Result<Document, RunError> {
    let fields = &input.fields;
    let document = checked(input, accepted)?;
    if fields.data_mode != DataMode::PerSecond {
        return Err(RunError::Unsupported(format!(
            "an {} run reads candles, which backtest::run does not open (BAR-4)",
            fields.data_mode.name()
        )));
    }
    fields.fill_model.per_second(fields.fill_delay_seconds)?;
    backtestable(input, &document)?;
    Ok(document)
}

pub(super) fn backtestable(input: &RunInput<'_>, document: &Document) -> Result<(), RunError> {
    let held = listed(document, input.catalogue)
        .map(|entry| reasons(document, entry))
        .unwrap_or_default();
    match held.is_empty() {
        true => Ok(()),
        false => Err(RunError::NotBacktestable(held)),
    }
}

pub(super) fn checked(input: &RunInput<'_>, accepted: Accepted) -> Result<Document, RunError> {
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
    let to_accept = issues
        .iter()
        .find(|issue| issue.code == Code::DteNoExpiry.name())
        .filter(|_| !accepted.dte_filter_not_applied)
        .cloned();
    issues.retain(|issue| !issue.is_warning());
    if !issues.is_empty() {
        return Err(RunError::Invalid(issues));
    }
    if let Some(warning) = to_accept {
        return Err(RunError::Invalid(vec![warning]));
    }
    super::matrix::supported(input, &document)?;
    Ok(document)
}

fn left_out_of(simulated: &Simulated, document: &Document) -> Vec<LeftOutCycle> {
    let cycles = simulated.left_out_cycles.iter();
    let cycles: Vec<Cycle> = cycles.map(|held| held.cycle.clone()).collect();
    left_out_cycles(&cycles, &simulated.trades, document)
}

fn base_view(
    input: &RunInput<'_>,
    document: &Document,
    rates: &[RiskFreeRateRow],
    simulated: &Simulated,
) -> Result<Adjusted, RunError> {
    let exchange = exchange(document)?;
    let run = Run {
        exchange,
        kind: super::matrix::kind(document)?,
        tables: Tables {
            charges: input.tables.charges,
            plan: input.brokerage,
        },
        unverified_rates: simulated.unverified_rates,
        capital_paise: input.fields.capital_paise,
        benchmark_sharpe: input.fields.benchmark_sharpe,
        risk_free_rates: rates
            .iter()
            .map(|row| RateUsed {
                id: row.id,
                effective_from: row.effective_from,
                rate_ppb: row.rate_ppb,
            })
            .collect(),
        strategy: input.strategy.clone(),
        intraday: document.strategy_type == StrategyType::Intraday,
        books: Books::of(document),
        special_days: simulated.special_days.clone(),
        floors: SaleFloors {
            floors: simulated.floors.clone(),
        },
        session_dte: simulated.session_dte.clone(),
    };
    let stored = Stored {
        fills: &simulated.fills,
        trades: &simulated.trades,
        days: &simulated.days,
        path: &simulated.path,
    };
    let settings = base_view_settings(document, input.fields.special_sessions);
    let left_out = left_out_of(simulated, document);
    let counted_on = CountedOn::of(&simulated.left_out);
    Ok(adjust_counted(
        &stored,
        &settings,
        &run,
        &counted_on,
        &left_out,
    ))
}

pub fn base_view_settings(document: &Document, special_sessions: SpecialSessions) -> Settings {
    let settings = run_settings(document, special_sessions);
    match document.strategy_type {
        StrategyType::Intraday => settings,
        _ => without_day_filters(&settings),
    }
}

pub(super) fn record(
    input: &RunInput<'_>,
    document: &Document,
    simulated: &Simulated,
) -> Result<RunRecord, RunError> {
    let exchange = exchange(document)?;
    let fields = &input.fields;
    let days_traded = simulated
        .days
        .iter()
        .filter(|day| day.status == DayStatus::Traded)
        .count() as u32;
    Ok(RunRecord {
        strategy: input.strategy.clone(),
        document: serde_json::to_value(document).map_err(ResultsError::from)?,
        underlying: super::matrix::name(document).to_string(),
        exchange: exchange.name().to_string(),
        date_from: fields.date_from,
        date_to: fields.date_to,
        data_mode: fields.data_mode.name().to_string(),
        bar_timeframe: fields
            .bar_timeframe
            .map(|timeframe| timeframe.name().to_string()),
        fill_model: fields.fill_model.name().to_string(),
        fill_delay_seconds: fields.fill_delay_seconds,
        capital_paise: fields.capital_paise,
        benchmark_sharpe: fields.benchmark_sharpe,
        include_untrusted_days: fields.include_untrusted_days,
        brokerage_plan: input.brokerage.map(|plan| plan.name.to_string()),
        days_total: simulated.days.len() as u32,
        days_traded,
        left_out: simulated.left_out.clone(),
        rows: simulated.rows.clone(),
        unknown_charges: simulated.unknown_charges.clone(),
        special_sessions: fields.special_sessions,
        special_days: (!simulated.special_days.is_empty())
            .then(|| simulated.special_days.iter().copied().collect()),
        candles: None,
        chain_expiries: None,
        session_dte: simulated.session_dte.clone(),
        trade_session_dte: (document.dte_basis() == DteBasis::Session)
            .then(|| trade_session_dte(&simulated.trades, exchange, input.tables.holidays)),
        crosses_after_gaps: Some(crosses_after_gaps(&simulated.events)),
        held_decisions: Some(held_decisions(&simulated.events)),
        left_out_cycles: Some(left_out_of(simulated, document)).filter(|found| !found.is_empty()),
        splits: Some(rows_of(document, input.catalogue)).filter(|rows| !rows.is_empty()),
        share_scales: Some(scaled_days(&simulated.share_scales)).filter(|days| !days.is_empty()),
        stand_ins: Some(stand_ins_of(document, input.catalogue)).filter(|found| !found.is_empty()),
        ssp_core_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/run.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/matrix.rs"]
mod matrix_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/benchmark.rs"]
mod benchmark_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/path.rs"]
mod path_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/special.rs"]
mod special_tests;

use super::day::{DayRun, DaySetup};
use super::input::{DAY_BUDGET_BYTES, RunError, RunInput};
use super::matrix::{day_sources, expression_sources, needs_chain, needs_matrix};
use super::session::{RunDays, exchange, traded_underlying, window};
use super::vix::{CANONICAL_SOURCE, VixSource};
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::layout::{Underlying, list_chain_days, list_matrix_days};
use crate::calendar::days::IndexDay;
use crate::clock::sources::{ChainSource, MatrixSource, Sources};
use crate::clock::{DaySource, Opens, unix_second};
use crate::expr::Source;
use crate::results::events::Event;
use crate::spec::document::Document;
use crate::spec::expr_texts::programs;
use crate::spec::expressions::Expressions;
use crate::spec::expressions::WarmTracks;
use crate::spec::series::RunData;
use crate::view::Holds;
use crate::view::series::PriceSeries;
use crate::view::warmup::{WarmUp, WarmWalk, warm_up};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use time::{Date, Time};

const WARM_COLUMNS: [Column; 2] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Volume),
];

#[derive(Debug, Clone, Copy)]
pub(super) struct Warm<'a> {
    pub(super) dates: &'a [Date],
}

#[derive(Debug)]
pub struct ChainWarm {
    pub source: DaySource,
    pub dates: Vec<Date>,
}

pub fn chain_warm(
    archive: &Path,
    underlying: Underlying,
    document: &Document,
    before: Date,
    untrusted: bool,
) -> Result<ChainWarm, RunError> {
    Ok(ChainWarm {
        source: DaySource {
            archive: archive.to_path_buf(),
            underlying,
            columns: warm_chain_columns(std::slice::from_ref(document)),
            day_budget_bytes: DAY_BUDGET_BYTES,
        },
        dates: chain_dates(archive, underlying, before, untrusted)?,
    })
}

pub(super) fn chain_dates(
    archive: &Path,
    underlying: Underlying,
    before: Date,
    untrusted: bool,
) -> Result<Vec<Date>, RunError> {
    chain_dates_held(archive, (underlying, before, untrusted), None)
}

fn chain_dates_held(
    archive: &Path,
    (underlying, before, untrusted): (Underlying, Date, bool),
    held: Option<&RunDays>,
) -> Result<Vec<Date>, RunError> {
    let listing =
        list_chain_days(archive, None).map_err(|error| RunError::Archive(error.to_string()))?;
    let usable = listing
        .days
        .into_iter()
        .filter(|day| day.underlying == underlying && day.date < before)
        .filter_map(|files| {
            let date = files.date;
            let usable = match held.and_then(|held| held.days.get(&date)) {
                Some(day) => day.left_out(untrusted).is_none(),
                None => IndexDay::read(files).left_out(untrusted).is_none(),
            };
            usable.then_some(date)
        });
    Ok(usable.collect())
}

pub(super) fn warm_dates(
    input: &RunInput<'_>,
    document: &Document,
    held: Option<&RunDays>,
) -> Result<Vec<Date>, RunError> {
    let fields = input.fields;
    let after = fields.date_to.next_day().unwrap_or(Date::MAX);
    let untrusted = fields.include_untrusted_days;
    match held {
        Some(held) if needs_chain(document) => {
            let underlying = traded_underlying(document)?.0;
            chain_dates_held(input.archive, (underlying, after, untrusted), Some(held))
        }
        _ => warm_dates_before(input.archive, document, after, untrusted),
    }
}

pub fn warm_dates_before(
    archive: &Path,
    document: &Document,
    before: Date,
    untrusted: bool,
) -> Result<Vec<Date>, RunError> {
    if needs_chain(document) {
        let underlying = traded_underlying(document)?.0;
        return chain_dates(archive, underlying, before, untrusted);
    }
    let Some(kind) = needs_matrix(document) else {
        return Ok(Vec::new());
    };
    let listing = list_matrix_days(archive, kind).map_err(|e| RunError::Archive(e.to_string()))?;
    let earlier = listing.days.iter().map(|day| day.date);
    Ok(earlier.filter(|date| *date < before).collect())
}

fn warm_chain_columns(documents: &[Document]) -> Vec<Column> {
    let spot_only = documents
        .iter()
        .flat_map(expression_sources)
        .all(|source| source == Source::Spot);
    match spot_only {
        true => Vec::new(),
        false => WARM_COLUMNS.to_vec(),
    }
}

pub(super) fn warm_sources(
    input: &RunInput<'_>,
    documents: &[Document],
) -> Result<Sources, RunError> {
    warm_sources_at(input.archive, documents)
}

pub fn warm_sources_at(archive: &Path, documents: &[Document]) -> Result<Sources, RunError> {
    let held = day_sources(archive, documents)?;
    let needed = |wanted: fn(&Document) -> bool| documents.first().is_some_and(wanted);
    let columns = WARM_COLUMNS.to_vec();
    let chain = held.chain.filter(|_| needed(needs_chain));
    let chain = chain.map(|chain| ChainSource {
        columns: warm_chain_columns(documents),
        ..chain
    });
    let matrices = held.matrices.into_iter();
    let matrices = matrices.filter(|_| needed(|document| needs_matrix(document).is_some()));
    let matrices = matrices.map(|matrix| MatrixSource {
        columns: columns.clone(),
        ..matrix
    });
    Ok(Sources {
        chain,
        matrices: matrices.collect(),
        ..held
    })
}

#[derive(Debug)]
pub struct WarmStart {
    walk: WarmWalk,
    tracks: WarmTracks,
    previous: Option<Date>,
}

impl WarmStart {
    pub fn is_short(&self) -> bool {
        self.walk.is_short()
    }
}

pub fn warm_begin<D>(
    run: &mut DayRun<'_, Arc<D>>,
    dates: &[Date],
    archived: &BTreeSet<Date>,
) -> Option<WarmStart>
where
    Arc<D>: Holds + Clone,
{
    let date = run.day.date();
    let previous = archived.range(..date).next_back().copied();
    let (view, strategy) = run.warm_view();
    let tracks = strategy.warm_tracks(view, previous)?;
    let walk = WarmWalk::begin(view, dates.iter().copied());
    Some(WarmStart {
        walk,
        tracks,
        previous,
    })
}

pub fn warm_take<'a, D>(
    run: &mut DayRun<'a, Arc<D>>,
    setup: &DaySetup<'a>,
    start: &mut WarmStart,
    date: Date,
    opened: Result<Arc<D>, String>,
) where
    Arc<D>: Holds + Clone,
{
    let (view, _) = run.warm_view();
    let mut closes = |date: Date, _: &PriceSeries| session_close(setup, date);
    start.walk.take(view, date, opened, &mut closes);
}

pub fn warm_end<D>(run: &mut DayRun<'_, Arc<D>>, start: WarmStart) -> Option<Event>
where
    Arc<D>: Holds + Clone,
{
    let date = run.day.date();
    let (view, strategy) = run.warm_view();
    strategy.warm_seed(view, start.previous, start.tracks);
    let report = start.walk.finish();
    (!report.shortages().is_empty()).then(|| shortfall(&report, date))
}

pub fn warm_day<'a, S: Opens>(
    run: &mut DayRun<'a, Arc<S::Day>>,
    setup: &DaySetup<'a>,
    source: &S,
    dates: &[Date],
    archived: &BTreeSet<Date>,
) -> Option<Event>
where
    Arc<S::Day>: Holds + Clone,
{
    let closes = |date: Date, _: &PriceSeries| session_close(setup, date);
    let date = run.day.date();
    let previous = archived.range(..date).next_back().copied();
    let (view, strategy) = run.warm_view();
    let tracks = strategy.warm_tracks(view, previous)?;
    let report = warm_up(source, dates.to_vec(), view, closes);
    strategy.warm_seed(view, previous, tracks);
    (!report.shortages().is_empty()).then(|| shortfall(&report, date))
}

fn shortfall(report: &WarmUp, date: Date) -> Event {
    let short = report
        .shortages()
        .iter()
        .map(|(track, missing)| json!({ "track": track, "bars_missing": missing }));
    let refused = report
        .refused()
        .iter()
        .map(|(day, why)| json!({ "date": day.to_string(), "why": why }));
    Event {
        ts: (unix_second(date, Time::MIDNIGHT) * 1000) as i64,
        date,
        kind: "warm_up_short".to_string(),
        leg: None,
        key: None,
        detail: json!({
            "days_read": report.read_days().len(),
            "short": short.collect::<Vec<_>>(),
            "refused": refused.collect::<Vec<_>>(),
        })
        .to_string(),
    }
}

fn session_close(setup: &DaySetup<'_>, date: Date) -> Option<Time> {
    let document = setup.document;
    let exchange = exchange(document).ok()?;
    let kind = super::matrix::session_kind(document).ok()?;
    let opened = window(setup.tables.sessions, document, exchange, date, kind, None);
    opened.ok().map(|window| window.close_time)
}

pub(super) fn expression_states(
    documents: &[Document],
    run: RunData,
) -> Result<Vec<Option<Mutex<Expressions>>>, RunError> {
    documents
        .iter()
        .map(|document| {
            let state = Expressions::of_run(document, run).map_err(RunError::Unsupported)?;
            Ok(state.map(Mutex::new))
        })
        .collect()
}

pub(super) fn named_vix(documents: &[Document], own: Option<&str>) -> BTreeSet<String> {
    let own = own.unwrap_or(CANONICAL_SOURCE);
    documents
        .iter()
        .flat_map(programs)
        .flat_map(|program| program.vix_origins().to_vec())
        .map(|origin| origin.unwrap_or_else(|| CANONICAL_SOURCE.to_string()))
        .filter(|name| name != own)
        .collect()
}

pub(super) fn named_sources(
    input: &RunInput<'_>,
    documents: &[Document],
    own: Option<&str>,
    dates: &[Date],
) -> Vec<(String, VixSource)> {
    let Some(document) = documents.first() else {
        return Vec::new();
    };
    let traded = super::matrix::name(document);
    let chain = super::vix::vix_from_own_day(document);
    named_vix(documents, own)
        .into_iter()
        .map(|name| {
            let source = VixSource::new(
                input.archive,
                input.store,
                traded,
                Some(&name),
                dates,
                chain,
            );
            (name, source)
        })
        .collect()
}

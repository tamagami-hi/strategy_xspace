use super::input::{DAY_BUDGET_BYTES, RunError, RunInput};
use super::session::{DayWindow, RunDays, traded_underlying};
use crate::archive::chain::columns::PriceField;
use crate::archive::layout::{
    MatrixKind, Underlying as Folder, chain_day_files, list_chain_days, list_matrix_days,
    matrix_day_files,
};
use crate::archive::matrix::columns::Leg;
use crate::calendar::days::IndexDay;
use crate::catalogue::object::Reason;
use crate::clock::sources::SourceDays;
use crate::clock::sources::{ChainSource, MatrixSource, Sources};
use crate::clock::{ClockError, Opens};
use crate::costs::lots::lot_size;
use crate::expr::Source;
use crate::sim::settle::ProxySource;
use crate::spec::document::{
    BreakoutSource, Document, Entry, FutureSlot, Instrument, StrategyType, Underlying,
};
use crate::spec::expr_texts::programs;
use crate::spec::underlying::EQUITY;
use crate::store::day_source::{StoreAccess, StoredSources};
use crate::tables::InstrumentKind;
use crate::view::{Holds, View};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use time::Date;

pub fn name(document: &Document) -> &str {
    match &document.underlying {
        Underlying::Index { name } => name,
        Underlying::Stock { symbol } => symbol,
    }
}

pub fn kind(document: &Document) -> Result<InstrumentKind, RunError> {
    let kinds: BTreeSet<_> = document
        .every_leg()
        .map(|leg| match leg.instrument {
            Instrument::Option { .. } => InstrumentKind::IndexOption,
            Instrument::Future { .. } => match document.underlying {
                Underlying::Index { .. } => InstrumentKind::IndexFuture,
                Underlying::Stock { .. } => InstrumentKind::StockFuture,
            },
            Instrument::Equity if document.strategy_type == StrategyType::Intraday => {
                InstrumentKind::EquityIntraday
            }
            Instrument::Equity => InstrumentKind::EquityDelivery,
        })
        .collect();
    kinds
        .iter()
        .rev()
        .copied()
        .find(|kind| *kind != InstrumentKind::IndexOption)
        .or(kinds.first().copied())
        .ok_or_else(|| RunError::Unsupported("no instrument legs".into()))
}

pub fn trades_options(document: &Document) -> bool {
    document
        .every_leg()
        .any(|leg| matches!(leg.instrument, Instrument::Option { .. }))
}

pub(super) fn needs_chain(document: &Document) -> bool {
    let reads_spot = matches!(
        &document.entry,
        Entry::RangeBreakout(rule) if rule.source == BreakoutSource::Spot
    );
    let index = matches!(document.underlying, Underlying::Index { .. });
    trades_options(document)
        || (reads_spot && index)
        || (index && expression_sources(document).iter().any(on_a_chain))
}

fn reads_chain(document: &Document) -> bool {
    let index = matches!(document.underlying, Underlying::Index { .. });
    needs_chain(document) || (index && named_sources(document).iter().any(on_a_chain))
}

pub(super) fn expression_sources(document: &Document) -> Vec<Source> {
    programs(document)
        .iter()
        .flat_map(|program| program.sources().to_vec())
        .collect()
}

fn named_sources(document: &Document) -> Vec<Source> {
    programs(document)
        .iter()
        .flat_map(|program| program.named_sources().to_vec())
        .collect()
}

fn on_a_chain(source: &Source) -> bool {
    matches!(source, Source::Spot | Source::Option(_))
}

pub(super) fn supported(input: &RunInput<'_>, document: &Document) -> Result<(), RunError> {
    let trades_equity = document
        .every_leg()
        .any(|leg| leg.instrument == Instrument::Equity);
    let symbol = name(document);
    let day = input.fields.date_from;
    let rows = input.tables.lot_sizes;
    if trades_equity && lot_size(rows, symbol, InstrumentKind::Equity, day).is_none() {
        let message = format!("{symbol} has no equity lot row");
        let reason = Reason::new("no_lot_size", Some(EQUITY), message).with("underlying", symbol);
        return Err(RunError::NotBacktestable(vec![reason]));
    }
    Ok(())
}

pub fn nearest_expiry(days: &impl Holds, document: &Document) -> Option<Date> {
    let kind = source_kind(document)?;
    let day = days.matrices().iter().find(|day| day.kind() == kind)?;
    let row = day.row_of(name(document))?;
    let held = |frame| Leg::ALL.map(|leg| day.expiry(frame, row, leg));
    (0..day.len())
        .flat_map(held)
        .flatten()
        .filter(|expiry| *expiry >= days.date())
        .min()
}

pub(super) fn expiring_today(days: &impl Holds, document: &Document) -> bool {
    let Some(kind) = source_kind(document) else {
        return false;
    };
    let Some(day) = days.matrices().iter().find(|day| day.kind() == kind) else {
        return false;
    };
    let row = day.row_of(name(document));
    document.every_leg().any(|leg| {
        let Instrument::Future { slot } = leg.instrument else {
            return false;
        };
        let held = match slot {
            FutureSlot::Current => Leg::FutCurrent,
            FutureSlot::Mid => Leg::FutMid,
            FutureSlot::Far => Leg::FutFar,
        };
        !day.is_empty() && row.and_then(|row| day.expiry(0, row, held)) == Some(days.date())
    })
}

pub(super) fn settlement_spots<D: Holds>(
    view: &View<'_, D>,
    days: &D,
    document: &Document,
) -> (Vec<(u64, Option<i64>)>, ProxySource) {
    if trades_options(document) {
        let spots = view.captured().map(|frame| (frame.second(), frame.spot()));
        return (spots.collect(), ProxySource::Chain);
    }
    let Some(kind) = source_kind(document) else {
        return (Vec::new(), ProxySource::Chain);
    };
    let spots = days
        .matrices()
        .iter()
        .find(|day| day.kind() == kind)
        .map_or_else(Vec::new, |day| {
            let row = day.row_of(name(document));
            let spot =
                |frame| row.and_then(|row| day.price(frame, row, Leg::Spot, PriceField::Ltp));
            (0..day.len())
                .map(|frame| (day.second(frame), spot(frame)))
                .collect()
        });
    (spots, ProxySource::Matrix(kind))
}

pub fn source_kind(document: &Document) -> Option<MatrixKind> {
    let is_future = |source: &Source| matches!(source, Source::Future(_));
    needs_matrix(document).or_else(|| {
        let named = named_sources(document);
        named.iter().any(is_future).then(|| matrix_kind(document))?
    })
}

pub(super) fn needs_matrix(document: &Document) -> Option<MatrixKind> {
    let reads_a_future = matches!(
        &document.entry,
        Entry::RangeBreakout(rule) if matches!(rule.source, BreakoutSource::Future(_))
    ) || expression_sources(document)
        .iter()
        .any(|source| matches!(source, Source::Future(_)));
    if !reads_a_future
        && document
            .every_leg()
            .all(|leg| matches!(leg.instrument, Instrument::Option { .. }))
    {
        return None;
    }
    matrix_kind(document)
}

fn matrix_kind(document: &Document) -> Option<MatrixKind> {
    Some(match document.underlying {
        Underlying::Index { .. } => MatrixKind::IndexFno,
        Underlying::Stock { .. } => MatrixKind::Stocks,
    })
}

pub(super) fn sources(input: &RunInput<'_>, documents: &[Document]) -> Result<Sources, RunError> {
    let document = documents
        .first()
        .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
    let held: BTreeSet<_> = documents
        .iter()
        .flat_map(crate::spec::series::columns)
        .collect();
    let columns: Vec<_> = held.into_iter().map(super::days::column_of).collect();
    let matrices = source_kind(document).map(|kind| MatrixSource {
        kind,
        symbols: vec![name(document).into()],
        columns: columns.clone(),
    });
    let chain = reads_chain(document)
        .then(|| traded_underlying(document).map(|(underlying, _)| underlying))
        .transpose()?
        .map(|underlying| ChainSource {
            underlying,
            columns,
        });
    let matrices = matrices.into_iter().collect();
    Ok(Sources {
        archive: input.archive.into(),
        chain,
        matrices,
        day_budget_bytes: DAY_BUDGET_BYTES,
    })
}

#[derive(Debug)]
pub(super) struct RunSource {
    sources: Sources,
    store: Option<StoreAccess>,
    matrix_optional: bool,
    chain_optional: bool,
    untrusted: bool,
}

pub(super) fn readable_chain(
    archive: &Path,
    underlying: Folder,
    date: Date,
    untrusted: bool,
) -> bool {
    match chain_day_files(archive, underlying, date) {
        Ok(Some(files)) => {
            let day = IndexDay::read(files);
            day.error().is_none() && (untrusted || !day.axis_untrusted())
        }
        Ok(None) => false,
        Err(_) => true,
    }
}

impl RunSource {
    fn held_on(&self, date: Date) -> Sources {
        let mut sources = self.sources.clone();
        let archive = &self.sources.archive;
        if self.matrix_optional {
            let absent = |kind| matches!(matrix_day_files(archive, kind, date), Ok(None));
            sources.matrices.retain(|source| !absent(source.kind));
        }
        if self.chain_optional {
            let readable = |source: &ChainSource| {
                readable_chain(archive, source.underlying, date, self.untrusted)
            };
            sources.chain = sources.chain.filter(readable);
        }
        sources
    }
}

impl Opens for RunSource {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let sources = self.held_on(date);
        match &self.store {
            None => sources.open(date),
            Some(store) => {
                let store = store.clone();
                StoredSources { sources, store }.open(date)
            }
        }
    }
}

pub(super) fn run_source(
    input: &RunInput<'_>,
    documents: &[Document],
) -> Result<RunSource, RunError> {
    let document = documents
        .first()
        .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
    Ok(RunSource {
        sources: sources(input, documents)?,
        store: input.store.cloned(),
        matrix_optional: needs_matrix(document).is_none(),
        chain_optional: !needs_chain(document),
        untrusted: input.fields.include_untrusted_days,
    })
}

pub(super) fn days(input: &RunInput<'_>, kind: MatrixKind) -> Result<RunDays, RunError> {
    let listing =
        list_matrix_days(input.archive, kind).map_err(|e| RunError::Archive(e.to_string()))?;
    let mut archived_dates: BTreeSet<_> = listing.days.into_iter().map(|day| day.date).collect();
    for other in [MatrixKind::IndexFno, MatrixKind::Stocks]
        .into_iter()
        .filter(|other| *other != kind)
    {
        match list_matrix_days(input.archive, other) {
            Ok(listing) => archived_dates.extend(listing.days.into_iter().map(|day| day.date)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(RunError::Archive(error.to_string())),
        }
    }
    match list_chain_days(input.archive, None) {
        Ok(listing) => archived_dates.extend(listing.days.into_iter().map(|day| day.date)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(RunError::Archive(error.to_string())),
    }
    let dates = archived_dates
        .iter()
        .copied()
        .filter(|date| input.fields.date_from <= *date && *date <= input.fields.date_to)
        .collect();
    Ok(RunDays {
        archived_dates,
        dates,
        days: BTreeMap::new(),
        left_out: BTreeMap::new(),
    })
}

pub(super) fn seconds(days: &impl Holds, window: DayWindow) -> Vec<u64> {
    let mut seconds = BTreeSet::new();
    if let Some(chain) = days.chain() {
        seconds.extend((0..chain.len()).map(|f| chain.second(f)));
    }
    for matrix in days.matrices() {
        seconds.extend((0..matrix.len()).map(|f| matrix.second(f)));
    }
    seconds
        .into_iter()
        .filter(|t| window.start <= *t && *t < window.end)
        .collect()
}

pub(super) fn captured(days: &impl Holds, document: &Document, window: DayWindow) -> usize {
    match source_kind(document).filter(|_| !trades_options(document)) {
        None => days.chain().map_or(0, |day| {
            day.first_from(window.end) - day.first_from(window.start)
        }),
        Some(kind) => days
            .matrices()
            .iter()
            .find(|day| day.kind() == kind)
            .map_or(0, |day| {
                day.first_from(window.end) - day.first_from(window.start)
            }),
    }
}

pub(super) fn spot(
    days: &impl Holds,
    document: &Document,
    second: u64,
    opening: bool,
) -> Option<i64> {
    match source_kind(document).filter(|_| !trades_options(document)) {
        None => {
            let day = days.chain()?;
            let frame = if opening {
                Some(day.first_from(second))
            } else {
                day.first_from(second).checked_sub(1)
            }?;
            (frame < day.len()).then(|| day.spot(frame)).flatten()
        }
        Some(kind) => {
            let day = days.matrices().iter().find(|day| day.kind() == kind)?;
            let row = day.row_of(name(document))?;
            let frame = if opening {
                Some(day.first_from(second))
            } else {
                day.first_from(second).checked_sub(1)
            }?;
            (frame < day.len())
                .then(|| day.price(frame, row, Leg::Spot, PriceField::Ltp))
                .flatten()
        }
    }
}

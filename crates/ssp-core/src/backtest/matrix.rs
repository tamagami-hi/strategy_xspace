use super::input::{DAY_BUDGET_BYTES, RunError, RunInput};
use super::session::{DayWindow, RunDays, traded_underlying};
use crate::archive::chain::columns::PriceField;
use crate::archive::layout::{MatrixKind, list_chain_days, list_matrix_days};
use crate::archive::matrix::columns::Leg;
use crate::clock::sources::{ChainSource, MatrixSource, Sources};
use crate::registry::key::SecurityKind;
use crate::spec::document::{Document, Instrument, StrategyType, Underlying};
use crate::tables::InstrumentKind;
use crate::view::Holds;
use std::collections::{BTreeMap, BTreeSet};

pub fn name(document: &Document) -> &str {
    match &document.underlying {
        Underlying::Index { name } => name,
        Underlying::Stock { symbol } => symbol,
    }
}

pub fn kind(document: &Document) -> Result<InstrumentKind, RunError> {
    let kinds: Vec<_> = document
        .legs
        .iter()
        .map(|leg| match leg.instrument {
            Instrument::Option { .. } => InstrumentKind::IndexOption,
            Instrument::Future { .. } => match document.underlying {
                Underlying::Index { .. } => InstrumentKind::IndexFuture,
                Underlying::Stock { .. } => InstrumentKind::StockFuture,
            },
            Instrument::Equity => InstrumentKind::EquityIntraday,
        })
        .collect();
    let first = kinds
        .first()
        .copied()
        .ok_or_else(|| RunError::Unsupported("no instrument legs".into()))?;
    if kinds.iter().any(|kind| *kind != first) {
        return Err(RunError::Unsupported(
            "mixed instrument kinds wait on per-leg sessions and adjustment wiring in T7b2".into(),
        ));
    }
    Ok(first)
}

pub(super) fn supported(input: &RunInput<'_>, document: &Document) -> Result<(), RunError> {
    if document
        .legs
        .iter()
        .any(|leg| leg.instrument == Instrument::Equity)
    {
        return Err(RunError::Unsupported(
            "equity lot metadata has no expiry-effective row contract (row 36)".into(),
        ));
    }
    let kind = kind(document)?;
    if kind != InstrumentKind::IndexOption {
        if document.strategy_type != StrategyType::Intraday {
            return Err(RunError::Unsupported("future holding waits on T7c".into()));
        }
        if document.filters.dte.is_some() {
            return Err(RunError::Unsupported(
                "matrix day-DTE attribution is unknown (row 37)".into(),
            ));
        }
        let expires = input.registry.keys().any(|(_, key)| {
            matches!(
                key.kind(),
                SecurityKind::IndexFuture | SecurityKind::StockFuture
            ) && key.symbol() == name(document)
                && key.expiry().is_some_and(|expiry| {
                    input.fields.date_from <= expiry && expiry <= input.fields.date_to
                })
        });
        if expires {
            return Err(RunError::Unsupported(
                "future expiry settlement waits on T7c".into(),
            ));
        }
    }
    Ok(())
}

pub fn source_kind(document: &Document) -> Option<MatrixKind> {
    if document
        .legs
        .iter()
        .all(|leg| matches!(leg.instrument, Instrument::Option { .. }))
    {
        return None;
    }
    Some(match document.underlying {
        Underlying::Index { .. } => MatrixKind::IndexFno,
        Underlying::Stock { .. } => MatrixKind::Stocks,
    })
}

pub(super) fn sources(input: &RunInput<'_>, document: &Document) -> Result<Sources, RunError> {
    let columns: Vec<_> = crate::spec::series::columns(document)
        .into_iter()
        .map(super::days::column_of)
        .collect();
    let (chain, matrices) = match source_kind(document) {
        Some(kind) => (
            None,
            vec![MatrixSource {
                kind,
                symbols: vec![name(document).into()],
                columns,
            }],
        ),
        None => (
            Some(ChainSource {
                underlying: traded_underlying(document)?.0,
                columns,
            }),
            Vec::new(),
        ),
    };
    Ok(Sources {
        archive: input.archive.into(),
        chain,
        matrices,
        day_budget_bytes: DAY_BUDGET_BYTES,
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
    match source_kind(document) {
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
    match source_kind(document) {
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

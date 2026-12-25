use super::input::{AdminRows, RunInput};
use super::matrix::{name, option_kind, trades_options};
use crate::catalogue::object::Catalogue;
use crate::clock::sources::SourceDays;
use crate::exchange::Exchange;
use crate::spec::document::{Document, Instrument, StrategyType};
use crate::spec::underlying::{listed, stand_ins};
use crate::splits::{SplitCause, Unscaled};
use crate::stand_ins::{NoLot, StandIns, charges_from, lots_from};
use crate::tables::{ChargeRow, InstrumentKind, LotSizeRow, Segment};
use time::Date;

pub fn stand_ins_of(document: &Document, catalogue: &Catalogue) -> StandIns {
    listed(document, catalogue).map_or_else(StandIns::default, |entry| stand_ins(document, entry))
}

pub(super) fn stand_ins_used(input: &RunInput<'_>, document: &Document) -> StandIns {
    let named = stand_ins_of(document, input.catalogue);
    named.used(input.tables.lot_sizes, input.tables.charges)
}

pub(super) fn stand_in_labels(input: &RunInput<'_>, document: &Document) -> Vec<String> {
    stand_ins_used(input, document).sentences(name(document))
}

pub(super) fn catalogue_of_both(
    document: &Document,
    seconds: &Catalogue,
    minutes: &Catalogue,
) -> Option<Catalogue> {
    let named = stand_ins_of(document, minutes);
    if named.is_empty() {
        return None;
    }
    let mut both = seconds.clone();
    let own = listed(document, minutes)?;
    match both
        .underlyings
        .iter_mut()
        .find(|entry| (entry.kind, &entry.name) == (own.kind, &own.name))
    {
        Some(entry) => {
            for other in &own.instruments {
                let held = entry.instruments.iter_mut();
                match held
                    .into_iter()
                    .find(|held| held.instrument == other.instrument)
                {
                    Some(held) => held.join_stand_ins(other),
                    None => entry.instruments.push(other.clone()),
                }
            }
        }
        None => both.underlyings.push(own.clone()),
    }
    Some(both)
}

#[derive(Debug)]
pub(super) struct StoodIn {
    lot_sizes: Vec<LotSizeRow>,
    charges: Vec<ChargeRow>,
}

impl StoodIn {
    pub(super) fn of(input: &RunInput<'_>, document: &Document) -> Option<Self> {
        let named = stand_ins_of(document, input.catalogue);
        (!named.is_empty()).then(|| Self {
            lot_sizes: named.lot_rows(input.tables.lot_sizes),
            charges: named.charge_rows(input.tables.charges),
        })
    }

    pub(super) fn over<'a>(held: Option<&'a Self>, input: &RunInput<'a>) -> RunInput<'a> {
        let tables = held.map_or(input.tables, |held| AdminRows {
            lot_sizes: &held.lot_sizes,
            charges: &held.charges,
            ..input.tables
        });
        RunInput { tables, ..*input }
    }
}

pub fn contracts_on(document: &Document, day: &SourceDays) -> Vec<(InstrumentKind, Date)> {
    let chain = day.chain().filter(|_| trades_options(document));
    let options = chain.map(|chain| (option_kind(document), chain.expiry_date()));
    let kind = InstrumentKind::future_on(document.underlying.kind());
    let slots = document.every_leg().filter_map(|leg| match leg.instrument {
        Instrument::Future { slot } => Some(slot.leg()),
        Instrument::Option { .. } | Instrument::Equity => None,
    });
    let expiry = |leg| {
        let own = day.matrices().iter().find_map(|matrix| {
            let row = matrix.row_of(name(document))?;
            (0..matrix.len()).find_map(|frame| matrix.expiry(frame, row, leg))
        });
        own.map(|expiry| (kind, expiry))
    };
    options
        .into_iter()
        .chain(slots.filter_map(expiry))
        .collect()
}

pub fn kinds_charged(document: &Document) -> Vec<InstrumentKind> {
    let on = document.underlying.kind();
    let intraday = document.strategy_type == StrategyType::Intraday;
    let trades = |wanted: InstrumentKind| {
        document.every_leg().any(|leg| match leg.instrument {
            Instrument::Option { .. } => wanted == InstrumentKind::option_on(on),
            Instrument::Future { .. } => wanted == InstrumentKind::future_on(on),
            Instrument::Equity => match wanted {
                InstrumentKind::EquityIntraday => true,
                InstrumentKind::EquityDelivery => !intraday,
                _ => false,
            },
        })
    };
    let in_the_order_of_a_catalogue = [
        InstrumentKind::option_on(on),
        InstrumentKind::future_on(on),
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ];
    let each = in_the_order_of_a_catalogue.into_iter();
    each.filter(|kind| trades(*kind)).collect()
}

pub fn own_rows_from(
    document: &Document,
    exchange: Exchange,
    (lot_sizes, charges): (&[LotSizeRow], &[ChargeRow]),
) -> Option<Date> {
    let mut latest = None;
    for kind in kinds_charged(document) {
        let from = charges_from(charges, (exchange, kind))?;
        latest = latest.max(Some(from));
        if kind.segment() == Segment::Fo {
            latest = latest.max(Some(lots_from(lot_sizes, name(document), kind)?));
        }
    }
    latest
}

pub fn gap_of<'g>(
    no_lot: &'g [NoLot],
    traded: &[(InstrumentKind, Date)],
) -> Option<(&'g NoLot, Date)> {
    no_lot.iter().find_map(|gap| {
        let mut own = traded
            .iter()
            .filter(|(kind, _)| *kind == gap.instrument_kind);
        let (_, expiry) = own.find(|(_, expiry)| (gap.from..=gap.to).contains(expiry))?;
        Some((gap, *expiry))
    })
}

pub fn without_a_lot(no_lot: &[NoLot], traded: &[(InstrumentKind, Date)]) -> Option<Unscaled> {
    let (gap, expiry) = gap_of(no_lot, traded)?;
    let why = format!(
        "{}: no lot size for its contract expiring {expiry}: {}",
        gap.underlying,
        gap.why()
    );
    let cause = SplitCause {
        first_day: gap.first_day,
        dated_too_early: false,
    };
    Some(Unscaled { cause, why })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/stood_in.rs"]
pub(super) mod tests;

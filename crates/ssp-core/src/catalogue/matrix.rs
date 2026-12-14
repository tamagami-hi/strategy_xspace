use crate::archive::layout::{INDICES_FNO, STOCKS, Underlying};
use crate::catalogue::build::{Inputs, Query};
use crate::catalogue::object::{InstrumentEntry, Reason, UnderlyingEntry};
use crate::catalogue::reasons::{no_charge_rates, no_days, no_lot_size, no_session, unclassified};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::registry::key::Key;
use crate::registry::table::Registry;
use crate::tables::{InstrumentKind, Segment};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub(crate) const SPOT: &str = "spot";
pub(crate) const FUTURES: &str = "futures";
pub(crate) const EQUITY: &str = "equity";
pub(crate) const STOCK: &str = "stock";

#[derive(Debug, Default)]
pub(crate) struct Held {
    days: BTreeSet<Date>,
    expiries: BTreeSet<Date>,
}

impl Held {
    pub(crate) fn new(days: BTreeSet<Date>, expiries: BTreeSet<Date>) -> Self {
        Self { days, expiries }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Holdings {
    index_spots: BTreeMap<Underlying, Held>,
    index_futures: BTreeMap<Underlying, Held>,
    equities: BTreeMap<String, Held>,
    stock_futures: BTreeMap<String, Held>,
}

impl Holdings {
    pub(crate) fn indices(&self) -> BTreeSet<Underlying> {
        let spots = self.index_spots.keys();
        spots.chain(self.index_futures.keys()).copied().collect()
    }

    pub(crate) fn stocks(&self) -> BTreeSet<&str> {
        let equities = self.equities.keys();
        let names = equities.chain(self.stock_futures.keys());
        names.map(String::as_str).collect()
    }
}

pub(crate) fn holdings(registry: &Registry, query: &Query) -> Holdings {
    let mut holdings = Holdings::default();
    for source in [INDICES_FNO, STOCKS] {
        for (date, ids) in registry.source_days(source) {
            for key in ids.iter().filter_map(|id| registry.key(*id)) {
                let held = match key {
                    Key::IndexSpot(index) => {
                        holdings.index_spots.entry(index.underlying).or_default()
                    }
                    Key::IndexFuture { index, .. } => {
                        holdings.index_futures.entry(index.underlying).or_default()
                    }
                    Key::Stock { symbol } => holdings.equities.entry(symbol.clone()).or_default(),
                    Key::StockFuture { symbol, .. } => {
                        holdings.stock_futures.entry(symbol.clone()).or_default()
                    }
                    Key::IndiaVix | Key::IndexOption { .. } | Key::StockOption { .. } => continue,
                };
                held_on(held, query, date, key);
            }
        }
    }
    holdings
}

fn held_on(held: &mut Held, query: &Query, date: Date, key: &Key) {
    if query.holds(date) {
        held.days.insert(date);
        held.expiries.extend(key.expiry());
    }
}

pub(crate) fn index_fno_instruments(
    inputs: &Inputs<'_>,
    query: &Query,
    underlying: Underlying,
    exchange: Option<Exchange>,
    holdings: &Holdings,
) -> Vec<InstrumentEntry> {
    let mut found = Vec::new();
    if let Some(held) = holdings.index_spots.get(&underlying) {
        let mut spot = entry(SPOT, INDICES_FNO, held);
        spot.canonical = Some(false);
        found.push(spot);
    }
    if let Some(held) = holdings.index_futures.get(&underlying) {
        let kind = InstrumentKind::IndexFuture;
        let reasons = futures_reasons(inputs, query, underlying.name(), exchange, kind, held);
        found.push(tradable(FUTURES, INDICES_FNO, held, reasons));
    }
    found
}

pub(crate) fn stock_entry(
    inputs: &Inputs<'_>,
    query: &Query,
    symbol: &str,
    holdings: &Holdings,
) -> UnderlyingEntry {
    let exchange = exchange_of(UnderlyingKind::Stock, symbol);
    let mut instruments = Vec::new();
    if let Some(held) = holdings.stock_futures.get(symbol) {
        let kind = InstrumentKind::StockFuture;
        let reasons = futures_reasons(inputs, query, symbol, exchange, kind, held);
        instruments.push(tradable(FUTURES, STOCKS, held, reasons));
    }
    if let Some(held) = holdings.equities.get(symbol) {
        let reasons = equity_reasons(inputs, query, symbol, exchange, held);
        instruments.push(tradable(EQUITY, STOCKS, held, reasons));
    }
    UnderlyingEntry {
        name: symbol.to_string(),
        kind: STOCK,
        exchange: exchange.map(Exchange::name),
        derivatives_segment: exchange.map(Exchange::derivatives_segment),
        backtestable: instruments
            .iter()
            .any(|found| found.backtestable == Some(true)),
        instruments,
        untrusted_days: Vec::new(),
        unregistered_days: Vec::new(),
        reasons: Vec::new(),
        sources: Vec::new(),
        minute_instruments: Vec::new(),
        option_expiries: Vec::new(),
    }
}

fn first_and_last(query: &Query, held: &Held) -> (Option<Date>, Option<Date>) {
    let first = held.days.first().copied();
    (query.from.or(first), query.to.or(held.days.last().copied()))
}

pub(crate) fn futures_reasons(
    inputs: &Inputs<'_>,
    query: &Query,
    name: &str,
    exchange: Option<Exchange>,
    kind: InstrumentKind,
    held: &Held,
) -> Vec<Reason> {
    let (from, to) = first_and_last(query, held);
    let mut reasons = Vec::new();
    if exchange.is_none() {
        reasons.push(unclassified(name, Some(FUTURES)));
    }
    if held.days.is_empty() {
        reasons.push(no_days(FUTURES, name, from, to));
    }
    let Some(exchange) = exchange else {
        return reasons;
    };
    let expiries = held.expiries.iter().copied();
    reasons.extend(no_lot_size(FUTURES, name, kind, expiries, inputs.lot_sizes));
    let Some(date) = from else {
        return reasons;
    };
    reasons.extend(no_charge_rates(
        FUTURES,
        inputs.charges,
        exchange,
        kind,
        date,
    ));
    reasons.extend(no_session(
        FUTURES,
        inputs.sessions,
        exchange,
        Segment::Fo,
        date,
    ));
    reasons
}

pub(crate) fn equity_reasons(
    inputs: &Inputs<'_>,
    query: &Query,
    name: &str,
    exchange: Option<Exchange>,
    held: &Held,
) -> Vec<Reason> {
    let (from, to) = first_and_last(query, held);
    let mut reasons = Vec::new();
    if held.days.is_empty() {
        reasons.push(no_days(EQUITY, name, from, to));
    }
    let (Some(exchange), Some(date)) = (exchange, from) else {
        return reasons;
    };
    for kind in [
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ] {
        reasons.extend(no_charge_rates(
            EQUITY,
            inputs.charges,
            exchange,
            kind,
            date,
        ));
    }
    reasons.extend(no_session(
        EQUITY,
        inputs.sessions,
        exchange,
        Segment::Cm,
        date,
    ));
    reasons
}

fn entry(instrument: &'static str, source: &str, held: &Held) -> InstrumentEntry {
    InstrumentEntry {
        instrument,
        source: source.to_string(),
        canonical: None,
        first_date: held.days.first().map(Date::to_string),
        last_date: held.days.last().map(Date::to_string),
        days: held.days.len() as u64,
        trusted_days: None,
        backtestable: None,
        reasons: None,
    }
}

pub(crate) fn tradable(
    instrument: &'static str,
    source: &str,
    held: &Held,
    reasons: Vec<Reason>,
) -> InstrumentEntry {
    let mut found = entry(instrument, source, held);
    found.backtestable = Some(reasons.is_empty());
    found.reasons = Some(reasons);
    found
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/matrix.rs"]
mod tests;

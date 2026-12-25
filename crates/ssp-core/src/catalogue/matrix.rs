use crate::archive::layout::{INDICES_FNO, STOCKS, Underlying};
use crate::archive::matrix::header::MAX_FUTURES;
use crate::catalogue::build::{Inputs, Query};
use crate::catalogue::judged::Judged;
use crate::catalogue::object::{InstrumentEntry, UnderlyingEntry};
use crate::catalogue::reasons::{charges, lots, no_days, no_session, unclassified};
use crate::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use crate::instrument::Kind;
use crate::scan::{ScanKind, ScanRecord, ScanState};
use crate::stand_ins::{Listed, StandIns};
use crate::tables::{InstrumentKind, Segment};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub(crate) const SPOT: &str = "spot";
pub(crate) const FUTURES: &str = "futures";
pub(crate) const EQUITY: &str = "equity";
pub(crate) const STOCK: &str = "stock";

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Held {
    days: BTreeSet<Date>,
    listed: BTreeSet<Listed>,
}

impl Held {
    pub(crate) fn new(days: BTreeSet<Date>, listed: BTreeSet<Listed>) -> Self {
        Self { days, listed }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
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

type Pairs = BTreeSet<(Date, Option<Date>)>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatrixDays {
    index_spots: BTreeMap<Underlying, Pairs>,
    index_futures: BTreeMap<Underlying, Pairs>,
    equities: BTreeMap<String, Pairs>,
    stock_futures: BTreeMap<String, Pairs>,
}

impl MatrixDays {
    pub fn fold(&mut self, record: &ScanRecord) {
        if record.kind != ScanKind::ArchiveMatrix || record.state != ScanState::Accepted {
            return;
        }
        for holding in record.holdings.iter().flatten() {
            let key = holding.key;
            let name = key.name();
            let index = || Underlying::from_name(name).filter(|_| name != INDIA_VIX);
            let pairs = match key.kind() {
                Kind::Idx => match index() {
                    Some(underlying) => self.index_spots.entry(underlying).or_default(),
                    None => continue,
                },
                Kind::Fut => match index() {
                    Some(underlying) => self.index_futures.entry(underlying).or_default(),
                    None => continue,
                },
                Kind::Eq => self.equities.entry(name.to_string()).or_default(),
                Kind::Sfut => self.stock_futures.entry(name.to_string()).or_default(),
                Kind::Opt | Kind::Sopt => continue,
            };
            pairs.insert((record.date, key.expiry()));
        }
    }

    pub fn latest_future(&self, name: &str, expiry: Date) -> Option<Date> {
        let index = Underlying::from_name(name).and_then(|index| self.index_futures.get(&index));
        let pairs = index.into_iter().chain(self.stock_futures.get(name));
        let held = pairs.flatten().filter(|(_, held)| *held == Some(expiry));
        held.map(|(date, _)| *date).max()
    }

    pub fn names(&self) -> BTreeSet<String> {
        let indices = self.index_spots.keys().chain(self.index_futures.keys());
        let stocks = self.equities.keys().chain(self.stock_futures.keys());
        let indices = indices.map(|underlying| underlying.name().to_string());
        indices.chain(stocks.cloned()).collect()
    }
}

pub(crate) fn by_slot(expiries: &[Date]) -> impl Iterator<Item = Listed> {
    let nearest = expiries.iter().take(MAX_FUTURES);
    nearest.enumerate().map(|(slot, expiry)| (*expiry, slot))
}

fn held_in<K: Ord + Clone>(pairs: &BTreeMap<K, Pairs>, query: &Query) -> BTreeMap<K, Held> {
    let held = |pairs: &Pairs| {
        let own = pairs.iter().filter(|(date, _)| query.holds(*date));
        let mut of_day: BTreeMap<Date, Vec<Date>> = BTreeMap::new();
        for (date, expiry) in own {
            of_day.entry(*date).or_default().extend(*expiry);
        }
        Held {
            listed: of_day
                .values()
                .flat_map(|expiries| by_slot(expiries))
                .collect(),
            days: of_day.into_keys().collect(),
        }
    };
    pairs
        .iter()
        .map(|(name, pairs)| (name.clone(), held(pairs)))
        .collect()
}

pub(crate) fn holdings(matrix: &MatrixDays, query: &Query) -> Holdings {
    Holdings {
        index_spots: held_in(&matrix.index_spots, query),
        index_futures: held_in(&matrix.index_futures, query),
        equities: held_in(&matrix.equities, query),
        stock_futures: held_in(&matrix.stock_futures, query),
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
        unscanned_days: Vec::new(),
        reasons: Vec::new(),
        sources: Vec::new(),
        minute_instruments: Vec::new(),
        option_expiries: Vec::new(),
        splits: Vec::new(),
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
) -> Judged {
    let (from, to) = first_and_last(query, held);
    let mut reasons = Vec::new();
    if exchange.is_none() {
        reasons.push(unclassified(name, Some(FUTURES)));
    }
    if held.days.is_empty() {
        reasons.push(no_days(FUTURES, name, from, to));
    }
    let judged = Judged::refused(reasons);
    let Some(exchange) = exchange else {
        return judged;
    };
    let listed = held.listed.iter().copied();
    let judged = judged.and(lots(FUTURES, name, kind, listed, inputs.lot_sizes));
    let Some(date) = from else {
        return judged;
    };
    let days = held.days.iter().copied();
    let session = no_session(FUTURES, inputs.sessions, exchange, Segment::Fo, date);
    judged
        .and(charges(
            FUTURES,
            inputs.charges,
            (exchange, kind),
            date,
            days,
        ))
        .and(Judged::refused(session))
}

pub(crate) fn equity_reasons(
    inputs: &Inputs<'_>,
    query: &Query,
    name: &str,
    exchange: Option<Exchange>,
    held: &Held,
) -> Judged {
    let (from, to) = first_and_last(query, held);
    let none = held.days.is_empty();
    let mut judged = Judged::refused(none.then(|| no_days(EQUITY, name, from, to)));
    let (Some(exchange), Some(date)) = (exchange, from) else {
        return judged;
    };
    for kind in [
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ] {
        let days = held.days.iter().copied();
        let traded = (exchange, kind);
        judged = judged.and(charges(EQUITY, inputs.charges, traded, date, days));
    }
    let session = no_session(EQUITY, inputs.sessions, exchange, Segment::Cm, date);
    judged.and(Judged::refused(session))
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
        stand_ins: StandIns::default(),
        bare_lots: None,
    }
}

pub(crate) fn tradable(
    instrument: &'static str,
    source: &str,
    held: &Held,
    judged: Judged,
) -> InstrumentEntry {
    entry(instrument, source, held).judged(judged)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/matrix.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/matrix_days.rs"]
mod days_tests;

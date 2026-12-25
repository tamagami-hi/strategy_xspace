use crate::archive::layout::Underlying;
use crate::candles::calendar::chain_days_at;
use crate::candles::names::{Place, Timeframe};
use crate::candles::path_source::chain_place_at;
use crate::candles::read::{candle_header, chain_header};
use crate::catalogue::build::Query;
use crate::catalogue::candle_stocks::candle_stock_entry;
use crate::catalogue::judged::Judged;
use crate::catalogue::object::{Catalogue, InstrumentEntry, RangeAsked, UnderlyingEntry};
use crate::catalogue::reasons::{charges, lots, no_days, no_session, unclassified};
use crate::catalogue::sources::MINUTES;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::stand_ins::StandIns;
use crate::tables::{ChargeRow, InstrumentKind, LotSizeRow, Segment, SessionRow};
use std::fmt::Debug;
use std::path::Path;
use time::Date;

const INDEX: &str = "index";
const OPTIONS: &str = "options";
const CHAIN_FOLDER: &str = "CHAIN";
const FUTURE_KIND: &str = "future";

pub trait ChainExpiry: Sync + Debug {
    fn expiry(&self, root: &Path, place: &Place) -> Option<Date>;

    fn futures(&self, root: &Path, place: &Place) -> Option<Vec<Date>> {
        listed_futures(root, place)
    }

    fn keep(&self) {}
}

fn listed_futures(root: &Path, place: &Place) -> Option<Vec<Date>> {
    let header = candle_header(root, place).ok()?;
    let listed = header.instruments.iter();
    let listed = listed.filter(|instrument| instrument.kind == FUTURE_KIND);
    let mut expiries: Vec<Date> = listed.filter_map(|instrument| instrument.expiry).collect();
    expiries.sort_unstable();
    Some(expiries)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ReadExpiry;

impl ChainExpiry for ReadExpiry {
    fn expiry(&self, root: &Path, place: &Place) -> Option<Date> {
        chain_header(root, place)
            .ok()
            .map(|header| header.expiry_date)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CandleInputs<'a> {
    pub root: &'a Path,
    pub timeframe: Timeframe,
    pub lot_sizes: &'a [LotSizeRow],
    pub charges: &'a [ChargeRow],
    pub sessions: &'a [SessionRow],
    pub expiries: &'a dyn ChainExpiry,
}

pub fn candle_catalogue(
    inputs: &CandleInputs<'_>,
    underlying: Underlying,
    query: &Query,
    as_of_ts: u64,
) -> Catalogue {
    catalogue_of(candle_entry(inputs, underlying, query), query, as_of_ts)
}

pub fn stock_candle_catalogue(
    inputs: &CandleInputs<'_>,
    symbol: &str,
    query: &Query,
    as_of_ts: u64,
) -> Catalogue {
    catalogue_of(candle_stock_entry(inputs, symbol, query), query, as_of_ts)
}

fn catalogue_of(entry: UnderlyingEntry, query: &Query, as_of_ts: u64) -> Catalogue {
    Catalogue {
        as_of_ts,
        range: (query.from.is_some() || query.to.is_some()).then(|| RangeAsked {
            from: query.from.map(|date| date.to_string()),
            to: query.to.map(|date| date.to_string()),
        }),
        include_untrusted_days: query.include_untrusted_days,
        underlyings: vec![entry],
    }
}

fn candle_entry(
    inputs: &CandleInputs<'_>,
    underlying: Underlying,
    query: &Query,
) -> UnderlyingEntry {
    let name = underlying.name();
    let exchange = exchange_of(UnderlyingKind::Index, name);
    let chain_days: Vec<(Date, Timeframe)> = chain_days_at(inputs.root, name, inputs.timeframe)
        .unwrap_or_default()
        .into_iter()
        .filter(|(date, _)| query.holds(*date))
        .collect();
    let judged = match exchange {
        None => Judged::refused([unclassified(name, Some(OPTIONS))]),
        Some(exchange) => option_reasons(inputs, (underlying, exchange), query, &chain_days),
    };
    let options = InstrumentEntry {
        instrument: OPTIONS,
        source: format!("{}/{CHAIN_FOLDER}/{name}", inputs.timeframe.folder()),
        canonical: None,
        first_date: chain_days.first().map(|(date, _)| date.to_string()),
        last_date: chain_days.last().map(|(date, _)| date.to_string()),
        days: chain_days.len() as u64,
        trusted_days: None,
        backtestable: None,
        reasons: None,
        stand_ins: StandIns::default(),
        bare_lots: None,
    }
    .judged(judged);
    UnderlyingEntry {
        name: name.to_string(),
        kind: INDEX,
        exchange: exchange.map(Exchange::name),
        derivatives_segment: exchange.map(Exchange::derivatives_segment),
        backtestable: options.backtestable == Some(true),
        instruments: vec![options],
        untrusted_days: Vec::new(),
        unscanned_days: Vec::new(),
        reasons: match exchange {
            None => vec![unclassified(name, None)],
            Some(_) => Vec::new(),
        },
        sources: vec![MINUTES],
        minute_instruments: vec![OPTIONS],
        option_expiries: Vec::new(),
        splits: Vec::new(),
    }
}

fn option_reasons(
    inputs: &CandleInputs<'_>,
    (underlying, exchange): (Underlying, Exchange),
    query: &Query,
    chain_days: &[(Date, Timeframe)],
) -> Judged {
    let name = underlying.name();
    let Some(first) = chain_days.first().map(|(date, _)| *date) else {
        return Judged::refused([no_days(OPTIONS, name, query.from, query.to)]);
    };
    let expiries = chain_days.iter().filter_map(|(date, folder)| {
        let place = chain_place_at(*folder, exchange, underlying, *date);
        inputs.expiries.expiry(inputs.root, &place)
    });
    let traded = (name, exchange, InstrumentKind::IndexOption);
    let days = chain_days.iter().map(|(date, _)| *date);
    let from = query.from.unwrap_or(first);
    option_row_reasons(inputs, traded, (from, days), expiries)
}

pub(crate) fn option_row_reasons(
    inputs: &CandleInputs<'_>,
    (name, exchange, kind): (&str, Exchange, InstrumentKind),
    (from, days): (Date, impl Iterator<Item = Date> + Clone),
    expiries: impl Iterator<Item = Date>,
) -> Judged {
    let charged = charges(OPTIONS, inputs.charges, (exchange, kind), from, days);
    let session = no_session(OPTIONS, inputs.sessions, exchange, Segment::Fo, from);
    let listed = expiries.map(|expiry| (expiry, 0));
    lots(OPTIONS, name, kind, listed, inputs.lot_sizes)
        .and(charged)
        .and(Judged::refused(session))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/candles.rs"]
mod tests;

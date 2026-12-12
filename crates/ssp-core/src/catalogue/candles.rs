use crate::archive::layout::Underlying;
use crate::candles::calendar::index_days_at;
use crate::candles::names::Timeframe;
use crate::candles::path_source::chain_place_at;
use crate::candles::read::chain_header;
use crate::catalogue::build::Query;
use crate::catalogue::object::{Catalogue, InstrumentEntry, RangeAsked, Reason, UnderlyingEntry};
use crate::catalogue::reasons::{no_charge_rates, no_days, no_lot_size, no_session, unclassified};
use crate::catalogue::sources::MINUTES;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::tables::{ChargeRow, InstrumentKind, LotSizeRow, Segment, SessionRow};
use std::path::Path;
use time::Date;

const INDEX: &str = "index";
const OPTIONS: &str = "options";
const CHAIN_FOLDER: &str = "CHAIN";

#[derive(Debug, Clone, Copy)]
pub struct CandleInputs<'a> {
    pub root: &'a Path,
    pub timeframe: Timeframe,
    pub lot_sizes: &'a [LotSizeRow],
    pub charges: &'a [ChargeRow],
    pub sessions: &'a [SessionRow],
}

pub fn candle_catalogue(
    inputs: &CandleInputs<'_>,
    underlying: Underlying,
    query: &Query,
    as_of_ts: u64,
) -> Catalogue {
    Catalogue {
        as_of_ts,
        range: (query.from.is_some() || query.to.is_some()).then(|| RangeAsked {
            from: query.from.map(|date| date.to_string()),
            to: query.to.map(|date| date.to_string()),
        }),
        include_untrusted_days: query.include_untrusted_days,
        underlyings: vec![candle_entry(inputs, underlying, query)],
    }
}

fn candle_entry(
    inputs: &CandleInputs<'_>,
    underlying: Underlying,
    query: &Query,
) -> UnderlyingEntry {
    let name = underlying.name();
    let exchange = exchange_of(UnderlyingKind::Index, name);
    let chain_days: Vec<Date> = index_days_at(inputs.root, name, inputs.timeframe)
        .map(|calendar| calendar.days)
        .unwrap_or_default()
        .into_iter()
        .filter(|day| day.chain && query.holds(day.date))
        .map(|day| day.date)
        .collect();
    let reasons = match exchange {
        None => vec![unclassified(name, Some(OPTIONS))],
        Some(exchange) => option_reasons(inputs, (underlying, exchange), query, &chain_days),
    };
    let options = InstrumentEntry {
        instrument: OPTIONS,
        source: format!("{}/{CHAIN_FOLDER}/{name}", inputs.timeframe.folder()),
        canonical: None,
        first_date: chain_days.first().map(Date::to_string),
        last_date: chain_days.last().map(Date::to_string),
        days: chain_days.len() as u64,
        trusted_days: None,
        backtestable: Some(reasons.is_empty()),
        reasons: Some(reasons),
    };
    UnderlyingEntry {
        name: name.to_string(),
        kind: INDEX,
        exchange: exchange.map(Exchange::name),
        derivatives_segment: exchange.map(Exchange::derivatives_segment),
        backtestable: options.backtestable == Some(true),
        instruments: vec![options],
        untrusted_days: Vec::new(),
        unregistered_days: Vec::new(),
        reasons: match exchange {
            None => vec![unclassified(name, None)],
            Some(_) => Vec::new(),
        },
        sources: vec![MINUTES],
    }
}

fn option_reasons(
    inputs: &CandleInputs<'_>,
    (underlying, exchange): (Underlying, Exchange),
    query: &Query,
    chain_days: &[Date],
) -> Vec<Reason> {
    let name = underlying.name();
    let Some(first) = chain_days.first().copied() else {
        return vec![no_days(OPTIONS, name, query.from, query.to)];
    };
    let kind = InstrumentKind::IndexOption;
    let mut reasons = Vec::new();
    reasons.extend(no_lot_size(
        OPTIONS,
        name,
        kind,
        chain_days.iter().filter_map(|date| {
            let place = chain_place_at(inputs.timeframe, exchange, underlying, *date);
            chain_header(inputs.root, &place)
                .ok()
                .map(|header| header.expiry_date)
        }),
        inputs.lot_sizes,
    ));
    let date = query.from.unwrap_or(first);
    reasons.extend(no_charge_rates(
        OPTIONS,
        inputs.charges,
        exchange,
        kind,
        date,
    ));
    reasons.extend(no_session(
        OPTIONS,
        inputs.sessions,
        exchange,
        Segment::Fo,
        date,
    ));
    reasons
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/candles.rs"]
mod tests;

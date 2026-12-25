use crate::candles::calendar::{CandleDate, stock_days};
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::read::candle_header;
use crate::catalogue::build::{Inputs, Query};
use crate::catalogue::candles::{CandleInputs, option_row_reasons};
use crate::catalogue::judged::Judged;
use crate::catalogue::matrix::{
    EQUITY, FUTURES, Held, MatrixDays, STOCK, equity_reasons, futures_reasons, tradable,
};
use crate::catalogue::object::{InstrumentEntry, UnderlyingEntry};
use crate::catalogue::reasons::{no_days, unclassified};
use crate::catalogue::sources::MINUTES;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::scan::ScanIndex;
use crate::spec::underlying::OPTIONS;
use crate::stand_ins::StandIns;
use crate::tables::InstrumentKind;
use std::collections::BTreeSet;
use time::Date;

const FUTURE_KIND: &str = "future";

pub(crate) fn candle_stock_entry(
    inputs: &CandleInputs<'_>,
    symbol: &str,
    query: &Query,
) -> UnderlyingEntry {
    let exchange = exchange_of(UnderlyingKind::Stock, symbol);
    let days: Vec<CandleDate> = stock_days(inputs.root, symbol)
        .map(|calendar| calendar.days)
        .unwrap_or_default()
        .into_iter()
        .filter(|day| query.holds(day.date))
        .collect();
    let (scans, matrix) = (ScanIndex::default(), MatrixDays::default());
    let rows = rows_of(inputs, &scans, &matrix);
    let held = |wanted: fn(&CandleDate) -> bool| -> BTreeSet<Date> {
        days.iter()
            .filter(|day| wanted(day))
            .map(|day| day.date)
            .collect()
    };
    let equity = Held::new(held(|day| day.spot), BTreeSet::new());
    let futures_days = held(|day| day.futures);
    let expiries = futures_expiries(inputs, symbol, &futures_days);
    let futures = Held::new(futures_days, expiries);
    let kind = InstrumentKind::StockFuture;
    let chain_days = held(|day| day.chain);
    let instruments: Vec<InstrumentEntry> = vec![
        options_entry(inputs, (symbol, exchange), query, &chain_days),
        tradable(
            FUTURES,
            &folder(Segment::Futures, Some(symbol)),
            &futures,
            futures_reasons(&rows, query, symbol, exchange, kind, &futures),
        ),
        tradable(
            EQUITY,
            &folder(Segment::Equity, None),
            &equity,
            equity_reasons(&rows, query, symbol, exchange, &equity),
        ),
    ];
    let minute_instruments = instruments
        .iter()
        .filter(|found| found.first_date.is_some())
        .map(|found| found.instrument)
        .collect();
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
        sources: vec![MINUTES],
        minute_instruments,
        option_expiries: Vec::new(),
        splits: Vec::new(),
    }
}

pub(crate) fn rows_of<'a>(
    inputs: &CandleInputs<'a>,
    scans: &'a ScanIndex,
    matrix: &'a MatrixDays,
) -> Inputs<'a> {
    Inputs {
        days: &[],
        scans,
        matrix,
        lot_sizes: inputs.lot_sizes,
        charges: inputs.charges,
        sessions: inputs.sessions,
    }
}

fn options_entry(
    inputs: &CandleInputs<'_>,
    (symbol, exchange): (&str, Option<Exchange>),
    query: &Query,
    days: &BTreeSet<Date>,
) -> InstrumentEntry {
    let judged = match (exchange, days.first()) {
        (None, _) => Judged::refused([unclassified(symbol, Some(OPTIONS))]),
        (Some(_), None) => Judged::refused([no_days(OPTIONS, symbol, query.from, query.to)]),
        (Some(exchange), Some(first)) => {
            let expiries = days.iter().filter_map(|date| {
                let place = Place {
                    timeframe: Timeframe::MINUTE,
                    segment: Segment::Chain,
                    exchange,
                    folder: Some(folder_name(symbol)),
                    date: *date,
                };
                inputs.expiries.expiry(inputs.root, &place)
            });
            let traded = (symbol, exchange, InstrumentKind::StockOption);
            let from = (query.from.unwrap_or(*first), days.iter().copied());
            option_row_reasons(inputs, traded, from, expiries)
        }
    };
    InstrumentEntry {
        instrument: OPTIONS,
        source: folder(Segment::Chain, Some(symbol)),
        canonical: None,
        first_date: days.first().map(Date::to_string),
        last_date: days.last().map(Date::to_string),
        days: days.len() as u64,
        trusted_days: None,
        backtestable: None,
        reasons: None,
        stand_ins: StandIns::default(),
        bare_lots: None,
    }
    .judged(judged)
}

fn folder(segment: Segment, name: Option<&str>) -> String {
    let named = name.map(|name| format!("/{}", folder_name(name)));
    format!(
        "{}/{}{}",
        Timeframe::MINUTE.folder(),
        segment.folder(),
        named.unwrap_or_default()
    )
}

pub(crate) fn futures_expiries(
    inputs: &CandleInputs<'_>,
    symbol: &str,
    days: &BTreeSet<Date>,
) -> BTreeSet<Date> {
    let mut expiries = BTreeSet::new();
    for date in days {
        let header = Exchange::ALL.into_iter().find_map(|exchange| {
            let place = Place {
                timeframe: Timeframe::MINUTE,
                segment: Segment::Futures,
                exchange,
                folder: Some(folder_name(symbol)),
                date: *date,
            };
            candle_header(inputs.root, &place).ok()
        });
        let listed = header.iter().flat_map(|header| header.instruments.iter());
        expiries.extend(
            listed
                .filter(|instrument| instrument.kind == FUTURE_KIND)
                .filter_map(|instrument| instrument.expiry)
                .filter(|expiry| expiry >= date),
        );
    }
    expiries
}

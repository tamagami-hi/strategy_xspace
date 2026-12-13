use crate::candles::calendar::{CandleDate, stock_days};
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::read::candle_header;
use crate::catalogue::build::{Inputs, Query};
use crate::catalogue::candles::CandleInputs;
use crate::catalogue::matrix::{
    EQUITY, FUTURES, Held, STOCK, equity_reasons, futures_reasons, tradable,
};
use crate::catalogue::object::{InstrumentEntry, UnderlyingEntry};
use crate::catalogue::sources::MINUTES;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::registry::table::Registry;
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
    let registry = Registry::default();
    let rows = Inputs {
        days: &[],
        registry: &registry,
        lot_sizes: inputs.lot_sizes,
        charges: inputs.charges,
        sessions: inputs.sessions,
    };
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
    let instruments: Vec<InstrumentEntry> = vec![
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
        sources: vec![MINUTES],
    }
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

fn futures_expiries(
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

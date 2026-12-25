use crate::archive::layout::Underlying;
use crate::candles::calendar::{CandleDate, chain_dates};
use crate::candles::names::Timeframe;
use crate::candles::path_source::chain_place_at;
use crate::catalogue::build::Query;
use crate::catalogue::candle_stocks::{futures_expiries, rows_of};
use crate::catalogue::candles::{CandleInputs, option_row_reasons};
use crate::catalogue::matrix::{Held, MatrixDays, equity_reasons, futures_reasons};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::scan::ScanIndex;
use crate::spec::underlying::{EQUITY, FUTURES, OPTIONS};
use crate::tables::{InstrumentKind, LotSizeRow};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub type RunsFrom = BTreeMap<&'static str, Option<Date>>;

pub fn index_runs_from(
    inputs: &CandleInputs<'_>,
    underlying: Underlying,
    chain: &BTreeMap<Date, Timeframe>,
    known: &BTreeMap<Date, Date>,
) -> RunsFrom {
    let name = underlying.name();
    let first = exchange_of(UnderlyingKind::Index, name).and_then(|exchange| {
        let own = |date: Date, folder: Timeframe| {
            let place = chain_place_at(folder, exchange, underlying, date);
            inputs.expiries.expiry(inputs.root, &place)
        };
        let expiry = |(date, folder): (&Date, &Timeframe)| match *folder {
            Timeframe::MINUTE => (*date, known.get(date).copied()),
            coarse => (*date, own(*date, coarse)),
        };
        let days: Vec<(Date, Option<Date>)> = chain.iter().map(expiry).collect();
        options_from(inputs, (name, exchange, InstrumentKind::IndexOption), &days)
    });
    BTreeMap::from([(OPTIONS, first)])
}

pub fn stock_runs_from(
    inputs: &CandleInputs<'_>,
    symbol: &str,
    days: &[CandleDate],
    known: &BTreeMap<Date, Date>,
) -> RunsFrom {
    let Some(exchange) = exchange_of(UnderlyingKind::Stock, symbol) else {
        return RunsFrom::new();
    };
    let held = |wanted: fn(&CandleDate) -> bool| -> Vec<Date> {
        let kept = days.iter().filter(|day| wanted(day));
        kept.map(|day| day.date).collect()
    };
    let chain = chain_dates(days).into_iter();
    let chain: Vec<_> = chain
        .map(|date| (date, known.get(&date).copied()))
        .collect();
    let (scans, matrix) = (ScanIndex::default(), MatrixDays::default());
    let rows = rows_of(inputs, &scans, &matrix);
    let from = |date: Date| Query {
        from: Some(date),
        ..Query::default()
    };
    let futures = first_backed(&held(|day| day.futures), |first, rest| {
        let listed = |date: &Date| futures_expiries(inputs, symbol, &BTreeSet::from([*date]));
        let expiries = rest.iter().map(listed).find(|listed| !listed.is_empty());
        let held = Held::new(BTreeSet::from([*first]), expiries.unwrap_or_default());
        let kind = InstrumentKind::StockFuture;
        futures_reasons(&rows, &from(*first), symbol, Some(exchange), kind, &held).on_own_rows()
    });
    let equity = first_backed(&held(|day| day.spot), |first, _| {
        let held = Held::new(BTreeSet::from([*first]), BTreeSet::new());
        equity_reasons(&rows, &from(*first), symbol, Some(exchange), &held).on_own_rows()
    });
    let traded = (symbol, exchange, InstrumentKind::StockOption);
    BTreeMap::from([
        (OPTIONS, options_from(inputs, traded, &chain)),
        (FUTURES, futures),
        (EQUITY, equity),
    ])
}

fn options_from(
    inputs: &CandleInputs<'_>,
    traded: (&str, Exchange, InstrumentKind),
    chain: &[(Date, Option<Date>)],
) -> Option<Date> {
    let own = inputs
        .lot_sizes
        .iter()
        .filter(|row| row.underlying == traded.0);
    let lots: Vec<LotSizeRow> = own.cloned().collect();
    let inputs = CandleInputs {
        lot_sizes: &lots,
        ..*inputs
    };
    let first = first_backed(chain, |(date, _), rest| {
        let expiries = rest.iter().filter_map(|(_, expiry)| *expiry);
        let days = (*date, std::iter::once(*date));
        option_row_reasons(&inputs, traded, days, expiries).on_own_rows()
    });
    first.map(|(date, _)| date)
}

fn first_backed<D: Copy>(days: &[D], backed: impl Fn(&D, &[D]) -> bool) -> Option<D> {
    let each: Vec<usize> = (0..days.len()).collect();
    let first = each.partition_point(|at| !backed(&days[*at], &days[*at..]));
    days.get(first).copied()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/runs_from.rs"]
mod tests;

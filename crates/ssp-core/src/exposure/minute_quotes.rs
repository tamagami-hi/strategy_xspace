use super::holding::{Contract, Holding};
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::assembly::{ListedLegs, MatrixAssembly, MatrixIdentity};
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::header::MAX_FUTURES;
use crate::candles::names::Timeframe;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathDayError;
use crate::candles::share_scale::AsTraded;
use crate::candles::stock_matrix::{Minutes, StockMinutes};
use crate::candles::stock_source::{StockNeeds, StockSource};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use time::Date;

const MILLIS: u64 = 1000;
const COLUMNS: [Column; 1] = [Column::Price(PriceField::Ltp)];
const FUTURE_LEGS: [Leg; MAX_FUTURES] = [Leg::FutCurrent, Leg::FutMid, Leg::FutFar];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotedMinutes {
    pub kind: MatrixKind,
    pub symbol: String,
    pub equity: bool,
    pub futures: bool,
}

pub fn quoted_of(holdings: &[Holding]) -> Vec<QuotedMinutes> {
    let mut found: BTreeMap<(MatrixKind, &str), (bool, bool)> = BTreeMap::new();
    for holding in holdings {
        if let Contract::Quoted {
            kind,
            symbol,
            expiry,
        } = &holding.contract
        {
            let needs = found.entry((*kind, symbol.as_str())).or_default();
            match expiry {
                None => needs.0 = true,
                Some(_) => needs.1 = true,
            }
        }
    }
    found
        .into_iter()
        .map(|((kind, symbol), (equity, futures))| QuotedMinutes {
            kind,
            symbol: symbol.to_string(),
            equity,
            futures,
        })
        .collect()
}

fn read_minutes(
    root: &Path,
    date: Date,
    wanted: &QuotedMinutes,
) -> Result<StockMinutes, PathDayError> {
    let needs = StockNeeds {
        equity: wanted.equity,
        futures: wanted.futures,
        options: false,
    };
    let source = StockSource::new(
        root.to_path_buf(),
        &wanted.symbol,
        PathOrder::Adverse,
        needs,
    )
    .ok_or_else(|| PathDayError::NoFutures {
        name: wanted.symbol.clone(),
        date,
    })?;
    source.minutes(date)
}

pub fn quoted_matrices(
    root: &Path,
    date: Date,
    (quoted, traded): (&[QuotedMinutes], Option<AsTraded>),
) -> Result<Vec<MatrixDay>, PathDayError> {
    let mut kinds: BTreeMap<MatrixKind, Vec<(String, StockMinutes)>> = BTreeMap::new();
    for wanted in quoted {
        let held = read_minutes(root, date, wanted)?;
        let equity = match (&held.equity, traded) {
            (Some(equity), Some(traded)) => Some(traded.minutes(equity)),
            _ => held.equity,
        };
        let minutes = StockMinutes { equity, ..held };
        let rows = kinds.entry(wanted.kind).or_default();
        rows.push((wanted.symbol.clone(), minutes));
    }
    Ok(kinds
        .into_iter()
        .map(|(kind, rows)| minute_matrix(kind, date, &rows))
        .collect())
}

fn listed(minutes: &StockMinutes) -> ListedLegs {
    let mut listed = [None; MAX_FUTURES];
    for (slot, (expiry, _)) in minutes.futures.iter().take(MAX_FUTURES).enumerate() {
        listed[slot] = Some(*expiry);
    }
    Some(listed)
}

fn legs(minutes: &StockMinutes) -> Vec<(Leg, &Minutes)> {
    let equity = minutes.equity.iter().map(|equity| (Leg::Spot, equity));
    let futures = FUTURE_LEGS
        .iter()
        .copied()
        .zip(minutes.futures.iter().map(|(_, held)| held));
    equity.chain(futures).collect()
}

fn minute_matrix(kind: MatrixKind, date: Date, rows: &[(String, StockMinutes)]) -> MatrixDay {
    let identity = MatrixIdentity {
        kind,
        date,
        duplicates: 0,
        refused_frames: 0,
    };
    let starts: BTreeSet<u64> = rows.iter().flat_map(|(_, held)| held.starts()).collect();
    let starts: Vec<u64> = starts.into_iter().collect();
    let minute = Timeframe::MINUTE;
    let stamps = starts
        .iter()
        .map(|start| (minute.close_second(*start) * MILLIS, 0));
    let symbols: Vec<String> = rows.iter().map(|(symbol, _)| symbol.clone()).collect();
    let listed: Vec<ListedLegs> = rows.iter().map(|(_, held)| listed(held)).collect();
    let mut assembly = MatrixAssembly::new(identity, &symbols, &COLUMNS, stamps, &listed);
    assembly.allocate();
    for (row, (_, held)) in rows.iter().enumerate() {
        for (leg, candles) in legs(held) {
            for (frame, start) in starts.iter().enumerate() {
                if let Some(cell) = candles.get(start) {
                    assembly.set_price(frame, row, leg, PriceField::Ltp, cell.close());
                }
            }
        }
    }
    let day = assembly.finish();
    match rows.iter().find_map(|(_, held)| held.futures_exchange) {
        Some(exchange) => day.with_futures_exchange(exchange),
        None => day,
    }
}

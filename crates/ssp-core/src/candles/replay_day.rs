mod build;
mod futures;
mod path;
mod running;

pub use futures::{CandleFutures, NoCandleFutures};

use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::layout::Underlying;
use crate::candles::error::{CandleFileError, CandleRefusal};
use crate::candles::frame::Cell;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::read::ChainDay;
use crate::candles::share_scale::{DayScale, ShareScale};
use crate::clock::sources::SourceDays;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::collections::BTreeMap;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;

const SIDES: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CandleDayError {
    #[error("{name} has no exchange classified, so no candle folder is read")]
    Unclassified { name: String },
    #[error("no candle file for {name} on {date}")]
    Missing { name: String, date: Date },
    #[error("{file} is refused: {error}")]
    Refused {
        file: String,
        error: CandleFileError,
    },
    #[error("{symbol} is not in the day's file")]
    NotListed { symbol: String },
    #[error("candles carry no {0} column")]
    Column(&'static str),
}

#[derive(Debug)]
pub struct ReadChain {
    pub place: Place,
    pub day: ChainDay,
}

#[derive(Debug)]
pub struct CandleReplayDay {
    files: Vec<Place>,
    timeframe: Timeframe,
    days: Arc<SourceDays>,
    spot: Vec<Cell>,
    vix: Vec<Cell>,
    legs: Vec<Cell>,
    width: usize,
    expiry: Option<Date>,
    spot_symbol: String,
    vix_symbol: Option<String>,
    refused: BTreeMap<CandleRefusal, u64>,
    futures: Result<CandleFutures, NoCandleFutures>,
    scale: Result<Option<DayScale>, String>,
}

impl CandleReplayDay {
    pub fn open_index(
        root: &Path,
        underlying: Underlying,
        date: Date,
        columns: &[Column],
    ) -> Result<Self, CandleDayError> {
        Self::open_index_read(root, underlying, date, columns).map(|(day, _)| day)
    }

    pub fn open_index_read(
        root: &Path,
        underlying: Underlying,
        date: Date,
        columns: &[Column],
    ) -> Result<(Self, Option<ReadChain>), CandleDayError> {
        let fields = candle_fields(columns)?;
        let name = underlying.name();
        let exchange = classified(UnderlyingKind::Index, name)?;
        let chain = day_place(Segment::Chain, exchange, Some(name), date);
        let spot = day_place(Segment::Index, exchange, Some(name), date);
        let futures = day_place(Segment::Futures, exchange, Some(name), date);
        if root.join(chain.relative()).is_file() {
            let place = chain.clone();
            let (replay, day) =
                build::chain_day(root, chain, underlying, columns, &fields, futures)?;
            return Ok((replay, Some(ReadChain { place, day })));
        }
        if root.join(spot.relative()).is_file() {
            let replay = build::spot_day(root, spot, name, columns, &fields, futures)?;
            return Ok((replay, None));
        }
        Err(CandleDayError::Missing {
            name: name.to_string(),
            date,
        })
    }

    pub fn open_stock(
        root: &Path,
        name: &str,
        date: Date,
        columns: &[Column],
        share: Option<&ShareScale>,
    ) -> Result<Self, CandleDayError> {
        let fields = candle_fields(columns)?;
        let exchange = classified(UnderlyingKind::Stock, name)?;
        let place = day_place(Segment::Equity, exchange, None, date);
        let symbol = equity_symbol(exchange, name);
        let futures = stock_futures(root, exchange, name, date);
        let held = root.join(futures.relative()).is_file();
        let day = match root.join(place.relative()).is_file() {
            true => build::stock_day(
                root,
                place,
                (name, &symbol),
                columns,
                &fields,
                (futures.clone(), share),
            ),
            false => Err(CandleDayError::Missing {
                name: name.to_string(),
                date,
            }),
        };
        match day {
            Err(CandleDayError::Missing { .. } | CandleDayError::NotListed { .. }) if held => {
                build::futures_day(root, futures, name, &symbol, columns, &fields)
            }
            day => day,
        }
    }

    pub fn files(&self) -> Vec<PathBuf> {
        let futures = self.futures.as_ref().ok().map(CandleFutures::file);
        let held = self.files.iter().map(Place::relative);
        held.chain(futures).collect()
    }

    pub fn futures(&self) -> Result<&CandleFutures, &NoCandleFutures> {
        self.futures.as_ref()
    }

    pub fn share_scale(&self) -> Result<Option<DayScale>, &str> {
        self.scale.as_ref().copied().map_err(String::as_str)
    }

    pub fn days(&self) -> Arc<SourceDays> {
        Arc::clone(&self.days)
    }

    pub fn len(&self) -> usize {
        self.spot.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spot.is_empty()
    }

    pub fn second(&self, frame: usize) -> u64 {
        match self.days.chain() {
            Some(chain) => chain.second(frame),
            None => self.days.matrices()[0].second(frame),
        }
    }

    pub fn seconds(&self) -> Vec<u64> {
        (0..self.len()).map(|frame| self.second(frame)).collect()
    }

    pub fn closed_by(&self, second: u64) -> Option<usize> {
        match self.days.chain() {
            Some(chain) => chain.at_or_before(second),
            None => self.days.matrices()[0].at_or_before(second),
        }
    }

    pub fn spot(&self, frame: usize) -> Cell {
        self.spot[frame]
    }

    pub fn vix(&self, frame: usize) -> Cell {
        self.vix.get(frame).copied().unwrap_or_default()
    }

    pub fn strikes(&self) -> &[i64] {
        match self.days.chain() {
            Some(chain) if !chain.is_empty() => chain.strikes(0),
            _ => &[],
        }
    }

    pub fn leg(&self, frame: usize, side: Side, position: usize) -> Option<Cell> {
        (position < self.width && frame < self.len())
            .then(|| self.legs[(frame * SIDES + side as usize) * self.width + position])
    }

    pub fn has_chain(&self) -> bool {
        self.days.chain().is_some()
    }

    pub fn expiry(&self) -> Option<Date> {
        self.expiry
    }

    pub fn spot_symbol(&self) -> &str {
        &self.spot_symbol
    }

    pub fn vix_symbol(&self) -> Option<&str> {
        self.vix_symbol.as_deref()
    }

    pub fn step_seconds(&self) -> u64 {
        self.timeframe.step_seconds()
    }

    pub fn refused(&self) -> &BTreeMap<CandleRefusal, u64> {
        &self.refused
    }

    pub fn heap_bytes(&self) -> usize {
        let futures = self.futures.as_ref().map_or(0, CandleFutures::heap_bytes);
        self.days.heap_bytes()
            + (self.spot.capacity() + self.vix.capacity() + self.legs.capacity())
                * size_of::<Cell>()
            + futures
    }
}

pub fn equity_symbol(exchange: Exchange, name: &str) -> String {
    format!("{}:{name}-EQ", exchange.name())
}

pub(super) fn stock_futures(root: &Path, exchange: Exchange, name: &str, date: Date) -> Place {
    let first = day_place(Segment::Futures, exchange, Some(name), date);
    let others = Exchange::ALL.into_iter().filter(|other| *other != exchange);
    std::iter::once(first.clone())
        .chain(others.map(|other| day_place(Segment::Futures, other, Some(name), date)))
        .find(|place| root.join(place.relative()).is_file())
        .unwrap_or(first)
}

fn classified(kind: UnderlyingKind, name: &str) -> Result<Exchange, CandleDayError> {
    exchange_of(kind, name).ok_or_else(|| CandleDayError::Unclassified {
        name: name.to_string(),
    })
}

fn day_place(segment: Segment, exchange: Exchange, name: Option<&str>, date: Date) -> Place {
    Place {
        timeframe: Timeframe::MINUTE,
        segment,
        exchange,
        folder: name.map(folder_name),
        date,
    }
}

fn candle_fields(columns: &[Column]) -> Result<Vec<PriceField>, CandleDayError> {
    columns
        .iter()
        .map(|column| match column {
            Column::Price(PriceField::Bid | PriceField::Ask) | Column::Quantity(_) => {
                Err(CandleDayError::Column(column.name()))
            }
            Column::Price(field) => Ok(*field),
        })
        .collect()
}

fn price_of(cell: &Cell, field: PriceField) -> Option<i64> {
    match field {
        PriceField::Ltp | PriceField::OhlcClose => cell.close(),
        PriceField::OhlcOpen => cell.open(),
        PriceField::OhlcHigh => cell.high(),
        PriceField::OhlcLow => cell.low(),
        PriceField::Bid | PriceField::Ask => None,
    }
}

fn merged(into: &mut BTreeMap<CandleRefusal, u64>, from: &BTreeMap<CandleRefusal, u64>) {
    for (refusal, count) in from {
        *into.entry(*refusal).or_default() += count;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/replay_day.rs"]
mod tests;

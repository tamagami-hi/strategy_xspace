use crate::replay::book::Instrument;
use crate::replay::refusal::{NoPrice, Refusal};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::{MatrixKind, matrix_day_files};
use ssp_core::archive::matrix::columns::Leg;
use ssp_core::archive::matrix::day::MatrixDay;
use ssp_core::backtest::input::DAY_BUDGET_BYTES;
use ssp_core::candles::replay_day::{CandleFutures, CandleReplayDay, NoCandleFutures};
use ssp_core::clock::Opens;
use ssp_core::clock::sources::{MatrixSource, SourceDays, Sources};
use ssp_core::instrument::of_day;
use ssp_core::instrument::{InstrumentKey, KeyError};
use ssp_core::store::day_source::{StoreAccess, StoredSources};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;

const FUTURE_LEGS: [Leg; 3] = [Leg::FutCurrent, Leg::FutMid, Leg::FutFar];
const FIRST_FRAME: usize = 0;
const MILLIS: u64 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoFutures {
    NoFile {
        folder: &'static str,
        date: Date,
    },
    NoRow {
        folder: &'static str,
        date: Date,
        symbol: String,
    },
    Unread {
        folder: &'static str,
        date: Date,
        error: String,
    },
    Candles(NoCandleFutures),
}

#[derive(Debug, Clone)]
pub struct FutureTape {
    kind: MatrixKind,
    source: Source,
}

#[derive(Debug, Clone)]
enum Source {
    Matrix { days: Arc<SourceDays>, row: usize },
    Candles(Arc<CandleReplayDay>),
}

#[derive(Debug, Clone)]
pub enum Futures {
    Held(FutureTape),
    Missing(NoFutures),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    pub price_paise: i64,
    pub price_ms: u64,
}

pub struct Asked<'a> {
    pub archive: &'a Path,
    pub store: Option<(PathBuf, usize)>,
    pub kind: MatrixKind,
    pub symbol: &'a str,
    pub date: Date,
}

pub fn futures_of(asked: Asked<'_>) -> Futures {
    let Asked {
        archive,
        store,
        kind,
        symbol,
        date,
    } = asked;
    let folder = kind.folder();
    if !matches!(matrix_day_files(archive, kind, date), Ok(Some(_))) {
        return Futures::Missing(NoFutures::NoFile { folder, date });
    }
    let sources = Sources {
        archive: archive.to_path_buf(),
        chain: None,
        matrices: vec![MatrixSource {
            kind,
            symbols: vec![symbol.to_string()],
            columns: vec![Column::Price(PriceField::Ltp)],
        }],
        day_budget_bytes: DAY_BUDGET_BYTES,
    };
    let opened = match store {
        Some((cache, limit)) => {
            let store = StoreAccess {
                cache,
                limit,
                allow_untrusted: false,
            };
            StoredSources { sources, store }.open(date)
        }
        None => sources.open(date),
    };
    let days = match opened {
        Ok(days) => days,
        Err(error) => {
            let error = error.to_string();
            return Futures::Missing(NoFutures::Unread {
                folder,
                date,
                error,
            });
        }
    };
    let matrix = days.matrix(kind);
    let row = matrix.and_then(|matrix| matrix.row_of(symbol).filter(|row| matrix.listed(*row)));
    match row {
        Some(row) => Futures::Held(FutureTape::new(Arc::new(days), kind, row)),
        None => Futures::Missing(NoFutures::NoRow {
            folder,
            date,
            symbol: symbol.to_string(),
        }),
    }
}

impl FutureTape {
    pub fn new(days: Arc<SourceDays>, kind: MatrixKind, row: usize) -> Self {
        let source = Source::Matrix { days, row };
        Self { kind, source }
    }

    pub fn kind(&self) -> MatrixKind {
        self.kind
    }

    pub fn future_key(&self, underlying: &str, expiry: Date) -> Result<InstrumentKey, KeyError> {
        let on = match &self.source {
            Source::Matrix { days, .. } => {
                days.matrix(self.kind).and_then(MatrixDay::futures_exchange)
            }
            Source::Candles(_) => None,
        };
        of_day::future_key(underlying, expiry, self.kind, on)
    }

    pub fn expiries(&self) -> Vec<Date> {
        match &self.source {
            Source::Matrix { days, row } => {
                let matrix = matrix_of(days, self.kind);
                let expiry = |leg| matrix.and_then(|matrix| matrix.expiry(FIRST_FRAME, *row, leg));
                FUTURE_LEGS.into_iter().filter_map(expiry).collect()
            }
            Source::Candles(day) => day
                .futures()
                .map(CandleFutures::expiries)
                .unwrap_or_default(),
        }
    }

    pub fn held(&self, expiry: Date, second: u64) -> Result<(), Refusal> {
        match &self.source {
            Source::Matrix { days, row } => matrix_held(days, self.kind, *row, expiry, second),
            Source::Candles(day) => {
                candle_futures(day).and_then(|futures| held_in(futures, expiry))
            }
        }
    }

    pub fn quote(&self, instrument: &Instrument, second: u64) -> Result<Quote, Refusal> {
        match &self.source {
            Source::Matrix { days, row } => matrix_quote(days, self.kind, *row, instrument, second),
            Source::Candles(day) => candle_quote(candle_futures(day)?, instrument, second),
        }
    }
}

pub fn candle_tape(day: &Arc<CandleReplayDay>, kind: MatrixKind) -> Futures {
    match day.futures() {
        Ok(_) => Futures::Held(FutureTape {
            kind,
            source: Source::Candles(Arc::clone(day)),
        }),
        Err(why) => Futures::Missing(NoFutures::Candles(why.clone())),
    }
}

fn candle_futures(day: &CandleReplayDay) -> Result<&CandleFutures, Refusal> {
    day.futures().map_err(|why| Refusal::NoFuture {
        why: NoFutures::Candles(why.clone()),
    })
}

fn held_in(futures: &CandleFutures, expiry: Date) -> Result<(), Refusal> {
    match futures.holds(expiry) {
        true => Ok(()),
        false => Err(Refusal::OtherFutures {
            asked: expiry,
            held: futures.expiries(),
        }),
    }
}

fn candle_quote(
    futures: &CandleFutures,
    instrument: &Instrument,
    second: u64,
) -> Result<Quote, Refusal> {
    let no_price = |why| Refusal::NoPrice {
        instrument: *instrument,
        second,
        why,
    };
    held_in(futures, instrument.expiry)?;
    let frame = futures.closed_by(second);
    let frame = frame.ok_or_else(|| no_price(NoPrice::NoFrame))?;
    let price = futures.close(frame, instrument.expiry);
    let price_paise = price.ok_or_else(|| no_price(NoPrice::NoTrade))?;
    Ok(Quote {
        price_paise,
        price_ms: futures.second(frame) * MILLIS,
    })
}

fn matrix_of(days: &SourceDays, kind: MatrixKind) -> Option<&MatrixDay> {
    days.matrix(kind).filter(|matrix| !matrix.is_empty())
}

fn leg_of(matrix: &MatrixDay, row: usize, frame: usize, expiry: Date) -> Result<Leg, Refusal> {
    let held = |leg: &Leg| matrix.expiry(frame, row, *leg);
    let found = FUTURE_LEGS
        .iter()
        .find(|leg| held(leg) == Some(expiry))
        .copied();
    found.ok_or_else(|| Refusal::OtherFutures {
        asked: expiry,
        held: FUTURE_LEGS.iter().filter_map(held).collect(),
    })
}

fn matrix_held(
    days: &SourceDays,
    kind: MatrixKind,
    row: usize,
    expiry: Date,
    second: u64,
) -> Result<(), Refusal> {
    let Some(matrix) = matrix_of(days, kind) else {
        return Err(Refusal::OtherFutures {
            asked: expiry,
            held: Vec::new(),
        });
    };
    let frame = matrix.at_or_before(second).unwrap_or(FIRST_FRAME);
    leg_of(matrix, row, frame, expiry).map(|_| ())
}

fn matrix_quote(
    days: &SourceDays,
    kind: MatrixKind,
    row: usize,
    instrument: &Instrument,
    second: u64,
) -> Result<Quote, Refusal> {
    let no_price = |why| Refusal::NoPrice {
        instrument: *instrument,
        second,
        why,
    };
    let matrix = matrix_of(days, kind).ok_or_else(|| no_price(NoPrice::NoFrame))?;
    let frame = matrix.at_or_before(second);
    let frame = frame.ok_or_else(|| no_price(NoPrice::NoFrame))?;
    let leg = leg_of(matrix, row, frame, instrument.expiry)?;
    let price = matrix.price(frame, row, leg, PriceField::Ltp);
    let price_paise = price.ok_or_else(|| no_price(NoPrice::NoTrade))?;
    Ok(Quote {
        price_paise,
        price_ms: matrix.timestamp_ms(frame),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/futures.rs"]
mod tests;

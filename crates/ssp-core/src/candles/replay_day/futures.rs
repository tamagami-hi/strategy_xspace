use super::merged;
use crate::candles::error::{CandleFileError, CandleRefusal};
use crate::candles::frame::Cell;
use crate::candles::names::Place;
use crate::candles::read::{Rows, read_candles};
use std::collections::BTreeMap;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use time::Date;

const FUTURE_KIND: &str = "future";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoCandleFutures {
    NoFile {
        file: String,
    },
    Refused {
        file: String,
        error: CandleFileError,
    },
}

#[derive(Debug)]
pub struct CandleFutures {
    place: Place,
    seconds: Vec<u64>,
    futures: Vec<CandleFuture>,
}

#[derive(Debug)]
pub(super) struct CandleFuture {
    expiry: Date,
    symbol: String,
    cells: Vec<Cell>,
}

pub(super) fn read_futures(
    root: &Path,
    place: Place,
    refused: &mut BTreeMap<CandleRefusal, u64>,
) -> Result<CandleFutures, NoCandleFutures> {
    let file = place.relative().display().to_string();
    if !root.join(place.relative()).is_file() {
        return Err(NoCandleFutures::NoFile { file });
    }
    let day = read_candles(root, &place, Rows::All)
        .map_err(|error| NoCandleFutures::Refused { file, error })?;
    merged(refused, &day.reading.refused);
    let frames = &day.reading.frames;
    let mut futures: Vec<CandleFuture> = day
        .rows
        .iter()
        .enumerate()
        .filter_map(|(cell, row)| {
            let instrument = &day.header.instruments[*row];
            let expiry = instrument
                .expiry
                .filter(|_| instrument.kind == FUTURE_KIND)?;
            let cells = frames.iter().map(|frame| frame.cells[cell]).collect();
            let symbol = instrument.symbol.clone();
            Some(CandleFuture {
                expiry,
                symbol,
                cells,
            })
        })
        .collect();
    futures.shrink_to_fit();
    Ok(CandleFutures {
        seconds: (0..frames.len()).map(|at| day.close_second(at)).collect(),
        futures,
        place,
    })
}

impl CandleFutures {
    pub fn file(&self) -> PathBuf {
        self.place.relative()
    }

    pub fn expiries(&self) -> Vec<Date> {
        self.futures.iter().map(|future| future.expiry).collect()
    }

    pub fn holds(&self, expiry: Date) -> bool {
        self.futures.iter().any(|future| future.expiry == expiry)
    }

    pub fn closed_by(&self, second: u64) -> Option<usize> {
        let after = self.seconds.partition_point(|close| *close <= second);
        after.checked_sub(1)
    }

    pub fn at(&self, second: u64) -> Option<usize> {
        self.seconds.binary_search(&second).ok()
    }

    pub fn second(&self, frame: usize) -> u64 {
        self.seconds[frame]
    }

    pub fn len(&self) -> usize {
        self.seconds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seconds.is_empty()
    }

    fn future(&self, expiry: Date) -> Option<&CandleFuture> {
        self.futures.iter().find(|future| future.expiry == expiry)
    }

    pub fn symbol(&self, expiry: Date) -> Option<&str> {
        self.future(expiry).map(|future| future.symbol.as_str())
    }

    pub fn cell(&self, frame: usize, expiry: Date) -> Option<Cell> {
        let future = self.future(expiry)?;
        Some(future.cells.get(frame).copied().unwrap_or_default())
    }

    pub fn close(&self, frame: usize, expiry: Date) -> Option<i64> {
        self.cell(frame, expiry)?.close()
    }

    pub fn heap_bytes(&self) -> usize {
        let cells: usize = self.futures.iter().map(|f| f.cells.capacity()).sum();
        let symbols: usize = self.futures.iter().map(|f| f.symbol.capacity()).sum();
        self.seconds.capacity() * size_of::<u64>()
            + self.futures.capacity() * size_of::<CandleFuture>()
            + cells * size_of::<Cell>()
            + symbols
    }
}

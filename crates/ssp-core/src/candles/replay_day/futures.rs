use super::merged;
use crate::candles::error::{CandleFileError, CandleRefusal};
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
    closes: Vec<Option<i64>>,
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
            let closes = frames
                .iter()
                .map(|frame| frame.cells[cell].close())
                .collect();
            Some(CandleFuture { expiry, closes })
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

    pub fn second(&self, frame: usize) -> u64 {
        self.seconds[frame]
    }

    pub fn close(&self, frame: usize, expiry: Date) -> Option<i64> {
        let future = self.futures.iter().find(|future| future.expiry == expiry)?;
        future.closes.get(frame).copied().flatten()
    }

    pub fn heap_bytes(&self) -> usize {
        let closes: usize = self.futures.iter().map(|f| f.closes.capacity()).sum();
        self.seconds.capacity() * size_of::<u64>()
            + self.futures.capacity() * size_of::<CandleFuture>()
            + closes * size_of::<Option<i64>>()
    }
}

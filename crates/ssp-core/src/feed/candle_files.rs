use super::FeedError;
use super::candle_pages::CandleRow;
use crate::candles::error::CandleFileError;
use crate::candles::frame::Cell;
use crate::candles::header::Instrument;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::read::{CandleDay, Rows, chain_header, read_candles, read_chain};
use crate::candles::replay_day::equity_symbol;
use crate::instrument::{InstrumentKey, Kind, OptionSide};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use time::Date;

const MINUTE_FOLDER: &str = "1MIN";
const FUTURE_KIND: &str = "future";
const MINUTE_MS: u64 = 60_000;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandleFiles {
    pub root: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Minute {
    pub start_ms: u64,
    pub instrument: usize,
    pub cell: Cell,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DayMinutes {
    pub rows: Vec<Minute>,
    pub refused_frames: u64,
}

impl CandleFiles {
    pub fn health(&self) -> &'static str {
        match std::fs::read_dir(self.root.join(MINUTE_FOLDER)) {
            Ok(_) => "ok",
            Err(_) => "unreadable",
        }
    }

    pub(super) fn is_held(&self, relative: &Path) -> Result<bool, FeedError> {
        match std::fs::metadata(self.root.join(relative)) {
            Ok(found) => Ok(found.is_file()),
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                Ok(false)
            }
            Err(error) => Err(FeedError::SourceRefused(format!(
                "{} could not be read: {error}",
                relative.display()
            ))),
        }
    }

    pub fn minutes(&self, keys: &[InstrumentKey], date: Date) -> Result<DayMinutes, FeedError> {
        let mut grouped: BTreeMap<Place, Vec<usize>> = BTreeMap::new();
        for (at, key) in keys.iter().enumerate() {
            grouped.entry(place_of(key, date)).or_default().push(at);
        }
        let mut day = DayMinutes::default();
        for (place, members) in grouped {
            if !self.is_held(&place.relative())? {
                continue;
            }
            let refused = |error| refusal(&place, &error);
            match place.segment {
                Segment::Chain => self.chain_rows(&place, keys, &members, &mut day, refused)?,
                _ => self.candle_rows(&place, keys, &members, &mut day, refused)?,
            }
        }
        day.rows
            .sort_unstable_by_key(|minute| (minute.start_ms, minute.instrument));
        Ok(day)
    }

    fn candle_rows(
        &self,
        place: &Place,
        keys: &[InstrumentKey],
        members: &[usize],
        day: &mut DayMinutes,
        refused: impl Fn(CandleFileError) -> FeedError,
    ) -> Result<(), FeedError> {
        let symbols: Vec<String> = members
            .iter()
            .map(|at| equity_symbol(keys[*at].venue(), keys[*at].name()))
            .collect();
        let rows = match place.segment {
            Segment::Equity => Rows::Symbols(&symbols),
            _ => Rows::All,
        };
        let read = read_candles(&self.root, place, rows).map_err(refused)?;
        day.refused_frames += read.reading.refused_frames();
        for (member, symbol) in members.iter().zip(&symbols) {
            if let Some(cell) = cell_of(&read, &keys[*member], symbol) {
                take_cells(&read, cell, *member, day);
            }
        }
        Ok(())
    }

    fn chain_rows(
        &self,
        place: &Place,
        keys: &[InstrumentKey],
        members: &[usize],
        day: &mut DayMinutes,
        refused: impl Fn(CandleFileError) -> FeedError,
    ) -> Result<(), FeedError> {
        let header = chain_header(&self.root, place).map_err(&refused)?;
        let listed: Vec<usize> = members
            .iter()
            .copied()
            .filter(|at| keys[*at].expiry() == Some(header.expiry_date))
            .collect();
        if listed.is_empty() {
            return Ok(());
        }
        let chain = read_chain(&self.root, place).map_err(refused)?;
        day.refused_frames += chain.reading.refused_frames();
        for member in listed {
            let key = &keys[member];
            for frame in &chain.reading.frames {
                let strike = i64::from(key.strike_paise());
                let Some(position) = frame.strikes.iter().position(|held| *held == strike) else {
                    continue;
                };
                let cells = match key.side() {
                    OptionSide::Pe => &frame.puts,
                    _ => &frame.calls,
                };
                if let Some(cell) = cells.get(position).filter(|cell| cell.exists()) {
                    day.rows.push(Minute {
                        start_ms: frame.timestamp_ms,
                        instrument: member,
                        cell: *cell,
                    });
                }
            }
        }
        Ok(())
    }
}

pub fn minute_row(minute: &Minute) -> Option<CandleRow> {
    let cell = &minute.cell;
    Some(CandleRow {
        instrument: minute.instrument,
        ts_open_ms: minute.start_ms,
        ts_close_ms: minute.start_ms + MINUTE_MS,
        open: cell.open()?,
        high: cell.high()?,
        low: cell.low()?,
        close: cell.close()?,
        volume: cell.volume(),
        oi: cell.oi(),
        gapped: Some(0),
        partial: Some(false),
        built: None,
        greeks: [
            cell.iv().map(|percent| percent / PERCENT),
            cell.delta(),
            cell.gamma(),
            cell.theta(),
            cell.vega(),
        ],
    })
}

fn place_of(key: &InstrumentKey, date: Date) -> Place {
    let venue = key.venue();
    let (segment, folder) = match key.kind() {
        Kind::Idx => (Segment::Index, Some(folder_name(key.name()))),
        Kind::Eq => (Segment::Equity, None),
        Kind::Fut | Kind::Sfut => (Segment::Futures, Some(folder_name(key.name()))),
        Kind::Opt | Kind::Sopt => (Segment::Chain, Some(folder_name(key.name()))),
    };
    Place {
        timeframe: Timeframe::MINUTE,
        segment,
        exchange: venue,
        folder,
        date,
    }
}

fn cell_of(read: &CandleDay, key: &InstrumentKey, symbol: &str) -> Option<usize> {
    match key.kind() {
        Kind::Eq => read.cell_of(symbol),
        Kind::Fut | Kind::Sfut => {
            let is_it = |item: &Instrument| item.kind == FUTURE_KIND && item.expiry == key.expiry();
            let row = read.header.instruments.iter().position(is_it)?;
            read.rows.iter().position(|held| *held == row)
        }
        _ => (!read.rows.is_empty()).then_some(0),
    }
}

fn take_cells(read: &CandleDay, cell: usize, member: usize, day: &mut DayMinutes) {
    for frame in &read.reading.frames {
        if let Some(found) = frame.cells.get(cell).filter(|found| found.exists()) {
            day.rows.push(Minute {
                start_ms: frame.timestamp_ms,
                instrument: member,
                cell: *found,
            });
        }
    }
}

fn refusal(place: &Place, error: &CandleFileError) -> FeedError {
    FeedError::SourceRefused(format!(
        "{} on {} is refused: {error}",
        place.relative().display(),
        place.date
    ))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candle_files.rs"]
mod tests;

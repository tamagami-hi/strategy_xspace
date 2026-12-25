use super::FeedError;
use super::candle_bars::row_of;
use super::candle_files::CandleFiles;
use super::candle_pages::{DAY_MS, DayRows, day_start_ms};
use crate::candles::read::Rows;
use crate::candles::replay_day::equity_symbol;
use crate::candles::year::{YearCandles, YearPlace, read_year};
use crate::instrument::{InstrumentKey, Kind};
use std::collections::BTreeMap;
use time::Date;

#[derive(Debug, Default)]
pub struct Years {
    held: BTreeMap<YearPlace, Option<YearCandles>>,
}

#[derive(Debug, Default)]
pub(super) struct YearDay {
    pub rows: DayRows,
    pub settled: Vec<bool>,
}

impl CandleFiles {
    pub(super) fn year_day(
        &self,
        keys: &[InstrumentKey],
        date: Date,
        years: &mut Years,
    ) -> Result<YearDay, FeedError> {
        let mut day = YearDay {
            rows: DayRows::default(),
            settled: vec![false; keys.len()],
        };
        let start = day_start_ms(date);
        years.held.retain(|place, _| place.year == date.year());
        for (at, key) in keys.iter().enumerate() {
            let Some(place) = year_place(key, date) else {
                continue;
            };
            if !years.held.contains_key(&place) {
                let read = self.read_year_of(&place, keys, date.year())?;
                if let Some(year) = &read {
                    day.rows.refused_frames += year.reading.refused_frames();
                }
                years.held.insert(place.clone(), read);
            }
            let Some(Some(year)) = years.held.get(&place) else {
                continue;
            };
            let Some(frame) = year.frame_on(date) else {
                continue;
            };
            day.settled[at] = true;
            let cell = match key.kind() {
                Kind::Eq => year.cell_of(&equity_symbol(key.venue(), key.name())),
                _ => (!year.rows.is_empty()).then_some(0),
            };
            let row = cell
                .and_then(|cell| frame.cells.get(cell))
                .filter(|cell| cell.has_every_price())
                .and_then(|cell| row_of(at, start, start + DAY_MS, cell));
            if let Some(mut row) = row {
                row.built = Some(false);
                day.rows.rows.push(row);
                day.rows.day_files.insert(year.header.source.clone());
            }
        }
        Ok(day)
    }

    fn read_year_of(
        &self,
        place: &YearPlace,
        keys: &[InstrumentKey],
        year: i32,
    ) -> Result<Option<YearCandles>, FeedError> {
        if !self.is_held(&place.relative())? {
            return Ok(None);
        }
        let symbols: Vec<String> = keys
            .iter()
            .filter(|key| {
                key.kind() == Kind::Eq && year_place_of(key, year).as_ref() == Some(place)
            })
            .map(|key| equity_symbol(key.venue(), key.name()))
            .collect();
        let rows = match place.folder {
            None => Rows::Symbols(&symbols),
            Some(_) => Rows::All,
        };
        read_year(&self.root, place, rows)
            .map(Some)
            .map_err(|error| {
                FeedError::SourceRefused(format!(
                    "{} is refused: {error}",
                    place.relative().display()
                ))
            })
    }
}

fn year_place(key: &InstrumentKey, date: Date) -> Option<YearPlace> {
    year_place_of(key, date.year())
}

fn year_place_of(key: &InstrumentKey, year: i32) -> Option<YearPlace> {
    match key.kind() {
        Kind::Idx => Some(YearPlace::index(key.venue(), key.name(), year)),
        Kind::Eq => Some(YearPlace::equity(key.venue(), year)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candle_years.rs"]
mod tests;

use super::FeedError;
use super::candle_files::{CandleFiles, Minute, minute_row};
use super::candle_pages::{CandleRow, DAY_MS, DayRows, day_start_ms};
use super::candle_years::Years;
use crate::candles::built::merged;
use crate::candles::frame::Cell;
use crate::candles::names::Timeframe;
use crate::candles::path_day::FrameGrid;
use crate::clock::unix_second;
use crate::instrument::{InstrumentKey, Kind};
use crate::tables::{InstrumentKind, Segment, SessionRow, session_for, session_in_force};
use crate::view::bars::BAR_ORIGIN;
use std::collections::BTreeMap;
use time::Date;

const MILLIS: u64 = 1_000;
const MINUTE: u64 = 60;
const PERCENT: f64 = 100.0;
const BAR_MINUTES: [(&str, u32); 6] = [
    ("3m", 3),
    ("5m", 5),
    ("10m", 10),
    ("15m", 15),
    ("30m", 30),
    ("60m", 60),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileFrame {
    Minute,
    Bars(Timeframe),
    Day,
}

impl FileFrame {
    pub fn parse(text: &str) -> Result<Self, FeedError> {
        match text {
            "1m" => Ok(Self::Minute),
            "1d" => Ok(Self::Day),
            _ => BAR_MINUTES
                .iter()
                .find(|(name, _)| *name == text)
                .and_then(|(_, minutes)| Timeframe::of_minutes(*minutes))
                .map(Self::Bars)
                .ok_or_else(|| FeedError::BadTimeframe(format!("{text} is not a timeframe"))),
        }
    }
}

impl CandleFiles {
    pub fn rows(
        &self,
        keys: &[InstrumentKey],
        date: Date,
        frame: FileFrame,
        sessions: &[SessionRow],
        years: &mut Years,
    ) -> Result<DayRows, FeedError> {
        let close = |key: &InstrumentKey| session_close(key, date, sessions);
        self.rows_to(keys, date, frame, &close, years)
    }

    pub fn rows_to(
        &self,
        keys: &[InstrumentKey],
        date: Date,
        frame: FileFrame,
        close_of: &dyn Fn(&InstrumentKey) -> Option<u64>,
        years: &mut Years,
    ) -> Result<DayRows, FeedError> {
        if frame == FileFrame::Day {
            return self.day_rows(keys, date, years);
        }
        let day = self.minutes(keys, date)?;
        let rows = match frame {
            FileFrame::Bars(timeframe) => {
                let mut rows: Vec<CandleRow> = by_key(&day.rows)
                    .iter()
                    .flat_map(|(at, minutes)| {
                        let close = close_of(&keys[*at]);
                        let grid = FrameGrid::of(timeframe).closing_at(close);
                        bars_of(*at, minutes, grid, close.is_some())
                    })
                    .collect();
                rows.sort_by_key(CandleRow::position);
                rows
            }
            _ => day.rows.iter().filter_map(minute_row).collect(),
        };
        Ok(DayRows {
            rows,
            refused_frames: day.refused_frames,
            ..DayRows::default()
        })
    }

    fn day_rows(
        &self,
        keys: &[InstrumentKey],
        date: Date,
        years: &mut Years,
    ) -> Result<DayRows, FeedError> {
        let year = self.year_day(keys, date, years)?;
        let mut rows = year.rows;
        let open: Vec<usize> = (0..keys.len()).filter(|at| !year.settled[*at]).collect();
        if !open.is_empty() {
            let asked: Vec<InstrumentKey> = open.iter().map(|at| keys[*at]).collect();
            let day = self.minutes(&asked, date)?;
            rows.refused_frames += day.refused_frames;
            for (at, minutes) in by_key(&day.rows) {
                rows.rows.extend(day_bar(open[at], &minutes, date));
            }
        }
        rows.rows.sort_by_key(CandleRow::position);
        Ok(rows)
    }
}

fn by_key(minutes: &[Minute]) -> BTreeMap<usize, Vec<&Minute>> {
    let mut grouped: BTreeMap<usize, Vec<&Minute>> = BTreeMap::new();
    for minute in minutes {
        grouped.entry(minute.instrument).or_default().push(minute);
    }
    grouped
}

fn session_close(key: &InstrumentKey, date: Date, sessions: &[SessionRow]) -> Option<u64> {
    let kind = match key.kind() {
        Kind::Fut => InstrumentKind::IndexFuture,
        Kind::Opt => InstrumentKind::IndexOption,
        Kind::Sfut => InstrumentKind::StockFuture,
        Kind::Sopt => InstrumentKind::StockOption,
        Kind::Idx | Kind::Eq => return None,
    };
    let row = session_for(sessions, key.venue(), kind, date)?;
    Some(unix_second(date, row.close_for(kind, key.expiry(), date)))
}

pub fn session_end(key: &InstrumentKey, date: Date, sessions: &[SessionRow]) -> Option<u64> {
    session_close(key, date, sessions).or_else(|| {
        let row = session_in_force(sessions, key.venue(), Segment::Fo, date)?;
        Some(unix_second(date, row.close))
    })
}

fn bars_of(at: usize, minutes: &[&Minute], grid: FrameGrid, marked: bool) -> Vec<CandleRow> {
    let mut grouped: BTreeMap<u64, Vec<&Minute>> = BTreeMap::new();
    for minute in minutes {
        let start = grid.bar_start(minute.start_ms / MILLIS);
        grouped.entry(start).or_default().push(minute);
    }
    grouped
        .into_iter()
        .filter_map(|(start, held)| {
            let traded_past = held
                .last()
                .is_some_and(|last| last.start_ms / MILLIS >= start + grid.length(start));
            let length = match traded_past {
                true => grid.bar_seconds(),
                false => grid.length(start),
            };
            let cell = merged(held.iter().map(|minute| &minute.cell));
            let missing = (length / MINUTE).saturating_sub(held.len() as u64);
            let mut row = row_of(at, start * MILLIS, (start + length) * MILLIS, &cell)?;
            row.gapped = Some(u32::try_from(missing * MINUTE).unwrap_or(u32::MAX));
            row.partial = (marked && !traded_past).then_some(length < grid.bar_seconds());
            Some(row)
        })
        .collect()
}

fn day_bar(at: usize, minutes: &[&Minute], date: Date) -> Option<CandleRow> {
    let opening = unix_second(date, BAR_ORIGIN) * MILLIS;
    let held = minutes.iter().filter(|minute| minute.start_ms >= opening);
    let cell = merged(held.map(|minute| &minute.cell));
    let start = day_start_ms(date);
    let cell = cell.has_every_price().then_some(cell)?;
    let mut row = row_of(at, start, start + DAY_MS, &cell)?;
    row.built = Some(true);
    Some(row)
}

pub(super) fn row_of(at: usize, open_ms: u64, close_ms: u64, cell: &Cell) -> Option<CandleRow> {
    Some(CandleRow {
        instrument: at,
        ts_open_ms: open_ms,
        ts_close_ms: close_ms,
        open: cell.open()?,
        high: cell.high()?,
        low: cell.low()?,
        close: cell.close()?,
        volume: cell.volume(),
        oi: cell.oi(),
        gapped: None,
        partial: None,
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candle_bars.rs"]
mod tests;

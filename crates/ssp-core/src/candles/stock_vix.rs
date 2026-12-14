use crate::candles::names::{Place, Segment, Timeframe};
use crate::candles::path::PathOrder;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::PathDayError;
use crate::candles::read::{CandleDay, Rows, read_candles};
use crate::candles::stock_bars::stock_bars;
use crate::candles::stock_matrix::{Minutes, StockMinutes};
use crate::exchange::{INDIA_VIX, UnderlyingKind, exchange_of};
use std::collections::BTreeSet;
use std::path::Path;
use time::Date;

const MILLIS: u64 = 1_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandleVix {
    frames: Vec<(u64, Option<i64>)>,
    grid: Option<FrameGrid>,
}

impl CandleVix {
    pub fn place(date: Date) -> Option<Place> {
        Some(Place {
            timeframe: Timeframe::MINUTE,
            segment: Segment::Index,
            exchange: exchange_of(UnderlyingKind::Index, INDIA_VIX)?,
            folder: Some(INDIA_VIX.to_string()),
            date,
        })
    }

    pub fn read(
        root: &Path,
        date: Date,
        (timeframe, close): (Timeframe, Option<u64>),
        order: PathOrder,
    ) -> Result<Option<Self>, PathDayError> {
        let Some(place) = Self::place(date).filter(|place| root.join(place.relative()).is_file())
        else {
            return Ok(None);
        };
        let day = read_candles(root, &place, Rows::All).map_err(|error| PathDayError::Refused {
            file: place.relative().display().to_string(),
            error,
        })?;
        let minutes = minutes_of(&day);
        let bars = match timeframe == Timeframe::MINUTE {
            true => minutes,
            false => {
                let held: BTreeSet<u64> = minutes.keys().copied().collect();
                let read = StockMinutes {
                    equity: Some(minutes),
                    ..StockMinutes::default()
                };
                let (bars, _) = stock_bars(&read, &held, (timeframe, close), place);
                bars.equity.unwrap_or_default()
            }
        };
        let grid = FrameGrid::of(timeframe).closing_at(close);
        let frames = bars
            .iter()
            .flat_map(|(start_ms, cell)| {
                let walk = order.walk(cell);
                grid.stamps(*start_ms)
                    .zip(walk)
                    .map(|(stamp, point)| (stamp / MILLIS, point.and_then(|p| p.price(cell))))
            })
            .collect();
        Ok(Some(Self {
            frames,
            grid: Some(grid),
        }))
    }

    pub fn frames(&self) -> &[(u64, Option<i64>)] {
        &self.frames
    }

    pub fn at_or_before(&self, second: u64) -> Option<i64> {
        let after = self.frames.partition_point(|(at, _)| *at <= second);
        let (at, price) = *self.frames.get(after.checked_sub(1)?)?;
        let bar_start = self.grid?.start_of(second);
        price.filter(|_| at > bar_start)
    }

    pub fn first_from(&self, second: u64) -> Option<(u64, Option<i64>)> {
        self.frames.get(self.from(second)).copied()
    }

    pub fn last_before(&self, second: u64) -> Option<i64> {
        self.frames.get(self.from(second).checked_sub(1)?)?.1
    }

    pub fn heap_bytes(&self) -> usize {
        self.frames.capacity() * size_of::<(u64, Option<i64>)>()
    }

    fn from(&self, second: u64) -> usize {
        self.frames.partition_point(|(at, _)| *at < second)
    }
}

fn minutes_of(day: &CandleDay) -> Minutes {
    day.reading
        .frames
        .iter()
        .filter_map(|frame| Some((frame.timestamp_ms, *frame.cells.first()?)))
        .filter(|(_, cell)| cell.exists())
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/stock_vix.rs"]
mod tests;

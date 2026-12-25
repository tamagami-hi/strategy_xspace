use crate::candles::chain::ChainFrame;
use crate::candles::frame::{Cell, GREEK_FLAGS, OI, PRESENT, VOLUME};
use crate::candles::names::{Place, Timeframe};
use crate::candles::path_day::FrameGrid;
use crate::candles::read::{ChainDay, Reading};
use std::collections::BTreeMap;

const MILLIS: u64 = 1_000;
const MINUTE: u64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartialBar {
    pub start_ms: u64,
    pub missing_ms: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    pub from: Place,
    pub partial: Vec<PartialBar>,
    pub minute_spots: Vec<(u64, Option<i64>)>,
}

impl Built {
    pub fn missing_minutes(&self) -> impl Iterator<Item = u64> + '_ {
        self.partial
            .iter()
            .flat_map(|bar| bar.missing_ms.iter().map(|ms| ms / MILLIS))
    }

    pub fn heap_bytes(&self) -> usize {
        self.minute_spots.capacity() * size_of::<(u64, Option<i64>)>()
            + self.partial.capacity() * size_of::<PartialBar>()
            + self
                .partial
                .iter()
                .map(|bar| bar.missing_ms.capacity() * size_of::<u64>())
                .sum::<usize>()
    }
}

pub fn built_bars(minutes: &ChainDay, timeframe: Timeframe, close: Option<u64>) -> ChainDay {
    let grid = FrameGrid::of(timeframe).closing_at(close);
    let mut bars: BTreeMap<u64, Vec<&ChainFrame>> = BTreeMap::new();
    let mut minute_spots = Vec::new();
    for frame in &minutes.reading.frames {
        let second = frame.timestamp_ms / MILLIS;
        if close.is_some_and(|close| second >= close) {
            continue;
        }
        minute_spots.push((second + MINUTE, frame.spot.close()));
        bars.entry(grid.bar_start(second)).or_default().push(frame);
    }
    let mut partial = Vec::new();
    let mut frames = Vec::with_capacity(bars.len());
    for (start, held) in bars {
        let missing_ms: Vec<u64> = (0..grid.length(start) / MINUTE)
            .map(|minute| (start + minute * MINUTE) * MILLIS)
            .filter(|ms| !held.iter().any(|frame| frame.timestamp_ms == *ms))
            .collect();
        if !missing_ms.is_empty() {
            partial.push(PartialBar {
                start_ms: start * MILLIS,
                missing_ms,
            });
        }
        frames.push(bar_of(start * MILLIS, &held));
    }
    ChainDay {
        place: Place {
            timeframe,
            ..minutes.place.clone()
        },
        header: minutes.header.clone(),
        reading: Reading {
            frames,
            refused: minutes.reading.refused.clone(),
            compressed_bytes: minutes.reading.compressed_bytes,
            body_bytes: minutes.reading.body_bytes,
        },
        built: Some(Built {
            from: minutes.place.clone(),
            partial,
            minute_spots,
        }),
        scale: minutes.scale,
    }
}

fn bar_of(timestamp_ms: u64, held: &[&ChainFrame]) -> ChainFrame {
    let first = held[0];
    let side = |of: fn(&ChainFrame) -> &[Cell]| -> Vec<Cell> {
        (0..first.width())
            .map(|at| merged(held.iter().map(|frame| &of(frame)[at])))
            .collect()
    };
    ChainFrame {
        timestamp_ms,
        sequence: first.sequence,
        spot: merged(held.iter().map(|frame| &frame.spot)),
        vix: merged(held.iter().map(|frame| &frame.vix)),
        strikes: first.strikes.clone(),
        calls: side(|frame| &frame.calls),
        puts: side(|frame| &frame.puts),
    }
}

pub(crate) fn merged<'c>(cells: impl Iterator<Item = &'c Cell>) -> Cell {
    let held: Vec<&Cell> = cells.filter(|cell| cell.exists()).collect();
    let (Some(first), Some(last)) = (held.first(), held.last()) else {
        return Cell::default();
    };
    let counted = held.iter().all(|cell| cell.flags & VOLUME != 0);
    let carried = last.flags & (OI | GREEK_FLAGS.iter().fold(0, |all, flag| all | flag));
    Cell {
        flags: PRESENT | if counted { VOLUME } else { 0 } | carried,
        open: first.open,
        high: held
            .iter()
            .map(|cell| cell.high)
            .max()
            .unwrap_or(first.high),
        low: held.iter().map(|cell| cell.low).min().unwrap_or(first.low),
        close: last.close,
        volume: if counted {
            held.iter().map(|cell| cell.volume).sum()
        } else {
            0
        },
        oi: last.oi,
        greeks: last.greeks,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/built.rs"]
mod tests;

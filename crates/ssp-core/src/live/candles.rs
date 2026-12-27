use crate::archive::chain::columns::{PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::candles::frame::{Cell, PRESENT, VOLUME};
use crate::candles::replay_day::CandleReplayDay;
use crate::live::day::{DayOf, RunningDay};
use crate::live::minute::Minute;
use crate::whatif::spot::MINUTE;
use std::collections::BTreeMap;
use std::sync::Arc;

const HELD_BACK: [u64; 2] = [MINUTE, 2 * MINUTE];

#[derive(Debug, Clone)]
pub struct MinuteCells {
    pub ends: u64,
    pub spot: Cell,
    pub vix: Cell,
    pub strikes: Arc<[i64]>,
    pub sides: [Vec<Cell>; 2],
}

#[derive(Debug, Default)]
pub struct RunningCandles {
    minutes: BTreeMap<u64, MinuteCells>,
}

fn cell_of(prices: impl Iterator<Item = i64>, volume: Option<u64>) -> Cell {
    let mut prices = prices.filter(|price| *price > 0);
    let Some(open) = prices.next() else {
        return Cell::default();
    };
    let whole = Cell {
        flags: PRESENT | volume.map_or(0, |_| VOLUME),
        open,
        high: open,
        low: open,
        close: open,
        volume: volume.unwrap_or_default(),
        ..Cell::default()
    };
    prices.fold(whole, |cell, price| Cell {
        high: cell.high.max(price),
        low: cell.low.min(price),
        close: price,
        ..cell
    })
}

fn volume_at_the_end(rows: &DayColumns, side: Side, strike: i64) -> Option<u64> {
    let last = rows.len().checked_sub(1)?;
    let at = rows.strikes(last).binary_search(&strike).ok()?;
    Some(rows.quantity(last, side, QuantityField::Volume, at))
}

fn leg(minute: &Minute, before: Option<&Minute>, side: Side, strike: i64) -> Cell {
    let rows = &minute.rows;
    let held = before.and_then(|before| volume_at_the_end(&before.rows, side, strike));
    let held = held.unwrap_or_default();
    let traded = (0..rows.len()).filter_map(|frame| {
        let at = rows.strikes(frame).binary_search(&strike).ok()?;
        let volume = rows.quantity(frame, side, QuantityField::Volume, at);
        rows.price(frame, side, PriceField::Ltp, at)
            .filter(|_| volume > held)
    });
    let volume = volume_at_the_end(rows, side, strike).map(|volume| volume - held.min(volume));
    cell_of(traded, volume)
}

impl MinuteCells {
    fn of(minute: &Minute, before: Option<&Minute>) -> Self {
        let rows = &minute.rows;
        let frames = 0..rows.len();
        let side = |side: Side, closes: &[Option<i64>]| {
            let strikes = minute.strikes.iter().zip(closes);
            let cells = strikes.map(|(strike, close)| match close {
                Some(_) => leg(minute, before, side, *strike),
                None => Cell::default(),
            });
            cells.collect()
        };
        Self {
            ends: minute.ends,
            spot: cell_of(frames.clone().filter_map(|frame| rows.spot(frame)), None),
            vix: cell_of(frames.filter_map(|frame| rows.vix(frame)), None),
            strikes: Arc::clone(&minute.strikes),
            sides: [
                side(Side::Call, &minute.calls),
                side(Side::Put, &minute.puts),
            ],
        }
    }

    pub fn cell(&self, side: Side, strike: i64) -> Cell {
        let at = self.strikes.binary_search(&strike).ok();
        let cell = at.and_then(|at| self.sides[side as usize].get(at));
        cell.copied().unwrap_or_default()
    }
}

impl RunningCandles {
    pub fn day(&mut self, day: &RunningDay, until: u64) -> CandleReplayDay {
        for minute in day.minutes() {
            let ends = minute.ends;
            let before = || HELD_BACK.iter().find_map(|back| day.minute(ends - back));
            self.minutes
                .entry(ends)
                .or_insert_with(|| MinuteCells::of(minute, before().map(Arc::as_ref)));
        }
        let of: &DayOf = day.of();
        let minutes = self.minutes.range(..=until);
        let minutes: Vec<&MinuteCells> = minutes.map(|(_, minute)| minute).collect();
        CandleReplayDay::of_the_running_day(of.identity(), &minutes)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/candles.rs"]
mod tests;

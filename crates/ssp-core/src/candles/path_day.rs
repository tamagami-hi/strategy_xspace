use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::candles::chain::ChainFrame;
use crate::candles::names::Timeframe;
use crate::candles::path::{POINTS, PathOrder, price_at};
use crate::candles::read::ChainDay;

pub const PATH_COLUMNS: [Column; 1] = [Column::Price(PriceField::Ltp)];
const MILLIS: u64 = 1_000;
const NINE_FIFTEEN_IST_AFTER_UTC_MIDNIGHT: u64 = 13_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameGrid {
    bar_seconds: u64,
}

impl FrameGrid {
    pub const MINUTE: Self = Self { bar_seconds: 60 };

    pub fn of(timeframe: Timeframe) -> Self {
        Self {
            bar_seconds: timeframe.step_seconds(),
        }
    }

    pub fn bar_seconds(self) -> u64 {
        self.bar_seconds
    }

    pub fn point_seconds(self) -> u64 {
        self.bar_seconds / POINTS as u64
    }

    pub fn offset(self, second: u64) -> u64 {
        let anchor = NINE_FIFTEEN_IST_AFTER_UTC_MIDNIGHT % self.bar_seconds;
        (second + self.bar_seconds - anchor) % self.bar_seconds
    }

    pub fn opens(self, second: u64) -> bool {
        self.offset(second) == self.point_seconds()
    }

    pub fn closes(self, second: u64) -> bool {
        self.offset(second) == 0
    }

    pub fn starts_bar(self, start_ms: u64) -> bool {
        start_ms.is_multiple_of(MILLIS) && self.closes(start_ms / MILLIS)
    }
}

pub fn off_grid(day: &ChainDay) -> bool {
    let grid = FrameGrid::of(day.place.timeframe);
    let frames = &day.reading.frames;
    frames
        .iter()
        .any(|frame| !grid.starts_bar(frame.timestamp_ms))
}

pub fn path_columns(day: &ChainDay, underlying: Underlying, order: PathOrder) -> DayColumns {
    let frames = &day.reading.frames;
    let identity = ChainIdentity {
        underlying,
        date: day.place.date,
        expiry_date: day.header.expiry_date,
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: day.reading.refused_frames(),
    };
    let axis = frames
        .first()
        .map(|frame| frame.strikes.clone())
        .unwrap_or_default();
    let grid = FrameGrid::of(day.place.timeframe);
    let stamps = frames
        .iter()
        .flat_map(|frame| point_stamps(grid, frame.timestamp_ms))
        .map(|stamp| (stamp, 0));
    let mut assembly = DayAssembly::new(identity, &PATH_COLUMNS, stamps, &[&axis]);
    assembly.allocate();
    for (minute, frame) in frames.iter().enumerate() {
        walk_minute(&mut assembly, minute * POINTS, frame, order);
    }
    assembly.finish()
}

fn point_stamps(grid: FrameGrid, start_ms: u64) -> impl Iterator<Item = u64> {
    let step = grid.point_seconds() * MILLIS;
    (1..=POINTS as u64).map(move |point| start_ms + point * step)
}

fn walk_minute(assembly: &mut DayAssembly, first: usize, frame: &ChainFrame, order: PathOrder) {
    let walk = order.walk(&frame.spot);
    let vix_walk = order.walk(&frame.vix);
    for (point, at) in (first..first + POINTS).enumerate() {
        assembly.set_spot(at, walk[point].and_then(|p| p.price(&frame.spot)));
        assembly.set_vix(at, vix_walk[point].and_then(|p| p.price(&frame.vix)));
        for (side, cells) in [(Side::Call, &frame.calls), (Side::Put, &frame.puts)] {
            for (position, cell) in cells.iter().enumerate() {
                let price = price_at(cell, walk[point], side);
                assembly.set_price(at, side, PriceField::Ltp, position, price);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/path_day.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/bar_frames.rs"]
mod bar_tests;

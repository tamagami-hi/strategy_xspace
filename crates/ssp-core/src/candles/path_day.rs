use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::candles::names::Timeframe;
use crate::candles::path::{POINTS, PathOrder, Point, price_at};
use crate::candles::read::ChainDay;

pub const PATH_COLUMNS: [Column; 1] = [Column::Price(PriceField::Ltp)];
pub const ADVERSE_COLUMNS: [Column; 3] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::OhlcHigh),
    Column::Price(PriceField::OhlcLow),
];
const EXTREMES: [usize; 2] = [1, 2];

pub fn path_columns_of(order: PathOrder) -> &'static [Column] {
    match order.is_adverse() {
        true => &ADVERSE_COLUMNS,
        false => &PATH_COLUMNS,
    }
}
const MILLIS: u64 = 1_000;
const NINE_FIFTEEN_IST_AFTER_UTC_MIDNIGHT: u64 = 13_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameGrid {
    bar_seconds: u64,
    close: Option<u64>,
}

impl FrameGrid {
    pub const MINUTE: Self = Self {
        bar_seconds: 60,
        close: None,
    };

    pub fn of(timeframe: Timeframe) -> Self {
        Self {
            bar_seconds: timeframe.step_seconds(),
            close: None,
        }
    }

    pub fn closing_at(self, close: Option<u64>) -> Self {
        Self { close, ..self }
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

    pub fn bar_start(self, second: u64) -> u64 {
        second - self.offset(second)
    }

    pub fn length(self, start: u64) -> u64 {
        match self.close {
            Some(close) if close > start => self.bar_seconds.min(close - start),
            _ => self.bar_seconds,
        }
    }

    pub fn is_short(self, start: u64) -> bool {
        self.length(start) < self.bar_seconds
    }

    pub fn stamps(self, start_ms: u64) -> impl Iterator<Item = u64> {
        let step = self.length(start_ms / MILLIS) / POINTS as u64 * MILLIS;
        (1..=POINTS as u64).map(move |point| start_ms + point * step)
    }

    pub fn point_seconds_at(self, second: u64) -> u64 {
        self.length(self.start_of(second)) / POINTS as u64
    }

    pub fn opens(self, second: u64) -> bool {
        let start = self.start_of(second);
        second - start == self.length(start) / POINTS as u64
    }

    pub fn closes(self, second: u64) -> bool {
        let start = self.start_of(second);
        second - start == self.length(start)
    }

    pub fn starts_bar(self, start_ms: u64) -> bool {
        start_ms.is_multiple_of(MILLIS) && self.offset(start_ms / MILLIS) == 0
    }

    pub fn point_of(self, second: u64) -> Option<usize> {
        let start = self.start_of(second);
        let step = self.point_seconds_at(second);
        let into = second.checked_sub(start)?;
        let whole = step > 0 && into > 0 && into.is_multiple_of(step);
        whole.then(|| usize::try_from(into / step).ok()?.checked_sub(1))?
    }

    pub fn start_of(self, stamp: u64) -> u64 {
        match self.offset(stamp) {
            0 => stamp.saturating_sub(self.bar_seconds),
            offset => stamp - offset,
        }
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
    walked_columns(day, underlying, order, FrameGrid::of(day.place.timeframe))
}

#[derive(Debug, Clone, Copy)]
pub struct MinuteCells<'a> {
    pub start_ms: u64,
    pub spot: Cell,
    pub vix: Cell,
    pub calls: &'a [Cell],
    pub puts: &'a [Cell],
}

impl<'a> MinuteCells<'a> {
    fn of(frame: &'a ChainFrame) -> Self {
        Self {
            start_ms: frame.timestamp_ms,
            spot: frame.spot,
            vix: frame.vix,
            calls: &frame.calls,
            puts: &frame.puts,
        }
    }
}

pub fn walked_columns(
    day: &ChainDay,
    underlying: Underlying,
    order: PathOrder,
    grid: FrameGrid,
) -> DayColumns {
    let frames = &day.reading.frames;
    let identity = ChainIdentity {
        underlying,
        date: day.place.date,
        expiry_date: day.header.expiry_date,
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: day.reading.refused_frames(),
    };
    let axis = frames.first().map_or(&[][..], |frame| &frame.strikes);
    let minutes: Vec<MinuteCells<'_>> = frames.iter().map(MinuteCells::of).collect();
    walked_minutes(identity, axis, &minutes, order, grid)
}

pub fn walked_minutes(
    identity: ChainIdentity,
    axis: &[i64],
    minutes: &[MinuteCells<'_>],
    order: PathOrder,
    grid: FrameGrid,
) -> DayColumns {
    let stamps = minutes
        .iter()
        .flat_map(|minute| grid.stamps(minute.start_ms))
        .map(|stamp| (stamp, 0));
    let columns = path_columns_of(order);
    let mut assembly = DayAssembly::new(identity, columns, stamps, &[axis]);
    assembly.allocate();
    for (at, minute) in minutes.iter().enumerate() {
        walk_minute(&mut assembly, at * POINTS, minute, order);
    }
    assembly.finish()
}

fn walk_minute(
    assembly: &mut DayAssembly,
    first: usize,
    minute: &MinuteCells<'_>,
    order: PathOrder,
) {
    let walk = order.walk();
    for (point, at) in (first..first + POINTS).enumerate() {
        assembly.set_spot(at, walk[point].and_then(|p| p.price(&minute.spot)));
        assembly.set_vix(at, walk[point].and_then(|p| p.price(&minute.vix)));
        for (side, cells) in [(Side::Call, minute.calls), (Side::Put, minute.puts)] {
            for (position, cell) in cells.iter().enumerate() {
                let price = price_at(cell, walk[point], side);
                assembly.set_price(at, side, PriceField::Ltp, position, price);
                if order.is_adverse() && EXTREMES.contains(&point) {
                    for extreme in [Point::High, Point::Low] {
                        let own = extreme.price(cell);
                        assembly.set_price(at, side, extreme.held_field(), position, own);
                    }
                }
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

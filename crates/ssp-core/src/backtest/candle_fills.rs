use super::candle_fills_stock::candle_of_stock;
use crate::archive::chain::columns::Side;
use crate::candles::cells::CandleCells;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::candles::path::{POINTS, PathOrder, Point, held_by};
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::Walked;
use crate::candles::read::ChainDay;
use crate::instrument::{InstrumentKey, OptionSide};
use crate::results::candles::{CandlePoint, FillBetween, FillCandle, FillFrame};
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::sim::together::LEGS_TOGETHER;
use std::collections::{BTreeMap, BTreeSet};

const MILLIS: i64 = 1_000;
const FRAMES: [FillFrame; POINTS] = [
    FillFrame::Open,
    FillFrame::Extreme1,
    FillFrame::Extreme2,
    FillFrame::Close,
];

pub(super) type Decided = (u16, InstrumentKey, i64);
pub(super) type Marks<'a> = (
    &'a BTreeMap<Decided, (i64, f64)>,
    &'a BTreeSet<u32>,
    &'a BTreeMap<Decided, Point>,
);

#[derive(Debug, Clone, Default)]
pub(super) struct FillMarks {
    crossed: BTreeMap<Decided, (i64, f64)>,
    floored: BTreeSet<u32>,
    together: BTreeMap<Decided, Point>,
}

impl FillMarks {
    pub(super) fn extend(&mut self, events: &[Event]) {
        self.crossed.extend(crossings(events));
        self.floored.extend(floors(events));
        self.together.extend(togethers(events));
    }

    pub(super) fn marks(&self) -> Marks<'_> {
        (&self.crossed, &self.floored, &self.together)
    }
}

pub(super) fn day_candles(
    (cells, walked): (&CandleCells, Walked),
    fills: &[Fill],
    marks: &FillMarks,
) -> Vec<FillCandle> {
    let kept = fills
        .iter()
        .filter(|fill| !fill.unfilled_at_close && !fill.is_settlement());
    let read = (walked.grid, walked.path);
    match cells {
        CandleCells::Chain(day) => kept
            .filter_map(|fill| candle_of(read, day, fill, marks.marks()))
            .collect(),
        CandleCells::Stock { .. } => kept
            .filter_map(|fill| candle_of_stock((cells, walked), fill, marks.marks()))
            .collect(),
    }
}

pub(super) fn floors(events: &[Event]) -> BTreeSet<u32> {
    events
        .iter()
        .filter(|event| event.kind == "sale_floored")
        .filter_map(|event| {
            let detail: serde_json::Value = serde_json::from_str(&event.detail).ok()?;
            u32::try_from(detail.get("fill_id")?.as_u64()?).ok()
        })
        .collect()
}

pub(super) fn togethers(events: &[Event]) -> BTreeMap<Decided, Point> {
    events
        .iter()
        .filter(|event| event.kind == LEGS_TOGETHER)
        .filter_map(|event| {
            let detail: serde_json::Value = serde_json::from_str(&event.detail).ok()?;
            let spot = Point::named(detail.get("spot")?.as_str()?)?;
            Some(((event.leg?, event.key?, event.ts), spot))
        })
        .collect()
}

pub(super) fn used_point(
    order: PathOrder,
    (point, side): (usize, Side),
    fill: &Fill,
    together: &BTreeMap<Decided, Point>,
) -> Option<Point> {
    match together.get(&(fill.leg, fill.key, fill.ts)) {
        Some(spot) => Some(spot.for_side(side)),
        None => order.read_point(point, held_by(fill.side), side),
    }
}

pub(super) fn crossings(events: &[Event]) -> BTreeMap<Decided, (i64, f64)> {
    events
        .iter()
        .filter(|event| event.kind == "order")
        .filter_map(|event| {
            let detail: serde_json::Value = serde_json::from_str(&event.detail).ok()?;
            let between = detail.get("between")?;
            let from = between.get("from_ms")?.as_i64()?;
            let fraction = between.get("fraction")?.as_f64()?;
            let order = (event.leg?, event.key?, event.ts);
            Some((order, (from, fraction)))
        })
        .collect()
}

fn between_of(
    grid: FrameGrid,
    fill: &Fill,
    crossed: &BTreeMap<Decided, (i64, f64)>,
) -> Option<FillBetween> {
    let (from, fraction) = crossed.get(&(fill.leg, fill.key, fill.decision_ts))?;
    let (_, point) = frame_of(grid, *from)?;
    Some(FillBetween {
        from: FRAMES[point],
        fraction: *fraction,
    })
}

pub(super) fn candle_of(
    (grid, order): (FrameGrid, PathOrder),
    day: &ChainDay,
    fill: &Fill,
    marks: Marks<'_>,
) -> Option<FillCandle> {
    let (minute_start, point) = frame_of(grid, fill.ts)?;
    let side = match fill.key.side() {
        OptionSide::Ce => Side::Call,
        OptionSide::Pe => Side::Put,
        OptionSide::None => return None,
    };
    let strike_paise = i64::from(fill.key.strike_paise());
    let frames = &day.reading.frames;
    let at = frames
        .binary_search_by_key(&u64::try_from(minute_start).ok()?, |frame| {
            frame.timestamp_ms
        })
        .ok()?;
    let frame = &frames[at];
    let cell = cell_of(frame, strike_paise, side)?;
    let used = used_point(order, (point, side), fill, marks.2)?;
    named(grid, fill, (minute_start, point), (cell, used), marks)
}

pub(super) fn named(
    grid: FrameGrid,
    fill: &Fill,
    (minute_start, point): (i64, usize),
    (cell, used): (&Cell, Point),
    (crossed, floored, _): Marks<'_>,
) -> Option<FillCandle> {
    let frame_name = match FRAMES[point] {
        FillFrame::Open if fill.decision_ts < fill.ts => FillFrame::NextOpen,
        named => named,
    };
    Some(FillCandle {
        fill_id: fill.fill_id,
        minute_start,
        open: cell.open()?,
        high: cell.high()?,
        low: cell.low()?,
        close: cell.close()?,
        frame: frame_name,
        point: point_name(used),
        between: between_of(grid, fill, crossed),
        floored: floored.contains(&fill.fill_id),
    })
}

pub(super) fn frame_of(grid: FrameGrid, ts: i64) -> Option<(i64, usize)> {
    let second = u64::try_from(ts.checked_div(MILLIS)?).ok()?;
    let start = grid.start_of(second);
    let (step, into) = (grid.point_seconds_at(second), second - start);
    if ts % MILLIS != 0 || step == 0 || into == 0 || !into.is_multiple_of(step) {
        return None;
    }
    let point = usize::try_from(into / step).ok()? - 1;
    Some((i64::try_from(start).ok()? * MILLIS, point))
}

fn cell_of(frame: &ChainFrame, strike_paise: i64, side: Side) -> Option<&Cell> {
    let position = frame
        .strikes
        .iter()
        .position(|strike| *strike == strike_paise)?;
    match side {
        Side::Call => frame.calls.get(position),
        Side::Put => frame.puts.get(position),
    }
}

fn point_name(point: Point) -> CandlePoint {
    match point {
        Point::Open => CandlePoint::Open,
        Point::High => CandlePoint::High,
        Point::Low => CandlePoint::Low,
        Point::Close => CandlePoint::Close,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_reads.rs"]
mod read_tests;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_candles.rs"]
mod tests;

use crate::archive::chain::columns::Side;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::candles::path::{POINTS, Point};
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::PathSource;
use crate::candles::read::ChainDay;
use crate::registry::key::Key;
use crate::registry::table::Registry;
use crate::results::candles::{CandleFills, CandlePoint, FillBetween, FillCandle, FillFrame};
use crate::results::events::Event;
use crate::results::fills::Fill;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

const MILLIS: i64 = 1_000;
const FRAMES: [FillFrame; POINTS] = [
    FillFrame::Open,
    FillFrame::Extreme1,
    FillFrame::Extreme2,
    FillFrame::Close,
];

type Decided = (u16, u32, i64);
type Marks<'a> = (&'a BTreeMap<Decided, (i64, f64)>, &'a BTreeSet<u32>);

pub(super) fn fill_candles(
    source: &PathSource,
    registry: &Registry,
    fills: &[Fill],
    events: &[Event],
) -> CandleFills {
    let crossed = crossings(events);
    let floored = floors(events);
    let mut by_day: BTreeMap<Date, Vec<&Fill>> = BTreeMap::new();
    for fill in fills {
        if !fill.unfilled_at_close && !fill.is_settlement() {
            by_day.entry(fill.date).or_default().push(fill);
        }
    }
    let mut found = Vec::new();
    for (date, day_fills) in by_day {
        let Ok(day) = source.read(date) else {
            continue;
        };
        let marks = (&crossed, &floored);
        found.extend(
            day_fills
                .into_iter()
                .filter_map(|fill| candle_of(source, registry, &day, fill, marks)),
        );
    }
    CandleFills { fills: found }
}

fn floors(events: &[Event]) -> BTreeSet<u32> {
    events
        .iter()
        .filter(|event| event.kind == "sale_floored")
        .filter_map(|event| {
            let detail: serde_json::Value = serde_json::from_str(&event.detail).ok()?;
            u32::try_from(detail.get("fill_id")?.as_u64()?).ok()
        })
        .collect()
}

fn crossings(events: &[Event]) -> BTreeMap<Decided, (i64, f64)> {
    events
        .iter()
        .filter(|event| event.kind == "order")
        .filter_map(|event| {
            let detail: serde_json::Value = serde_json::from_str(&event.detail).ok()?;
            let between = detail.get("between")?;
            let from = between.get("from_ms")?.as_i64()?;
            let fraction = between.get("fraction")?.as_f64()?;
            let order = (event.leg?, event.security_id?, event.ts);
            Some((order, (from, fraction)))
        })
        .collect()
}

fn between_of(
    grid: FrameGrid,
    fill: &Fill,
    crossed: &BTreeMap<Decided, (i64, f64)>,
) -> Option<FillBetween> {
    let (from, fraction) = crossed.get(&(fill.leg, fill.security_id, fill.decision_ts))?;
    let (_, point) = frame_of(grid, *from)?;
    Some(FillBetween {
        from: FRAMES[point],
        fraction: *fraction,
    })
}

fn candle_of(
    source: &PathSource,
    registry: &Registry,
    day: &ChainDay,
    fill: &Fill,
    (crossed, floored): Marks<'_>,
) -> Option<FillCandle> {
    let grid = source.grid();
    let (minute_start, point) = frame_of(grid, fill.ts)?;
    let Key::IndexOption {
        strike_paise, side, ..
    } = registry.key(fill.security_id)?
    else {
        return None;
    };
    let frames = &day.reading.frames;
    let at = frames
        .binary_search_by_key(&u64::try_from(minute_start).ok()?, |frame| {
            frame.timestamp_ms
        })
        .ok()?;
    let frame = &frames[at];
    let cell = cell_of(frame, *strike_paise, *side)?;
    let used = source.order().walk(&frame.spot)[point]?.for_side(*side);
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

fn frame_of(grid: FrameGrid, ts: i64) -> Option<(i64, usize)> {
    let second = ts.checked_div(MILLIS)?;
    let step = i64::try_from(grid.point_seconds()).ok()?;
    let offset = i64::try_from(grid.offset(u64::try_from(second).ok()?)).ok()?;
    if ts % MILLIS != 0 || offset % step != 0 {
        return None;
    }
    let point = match offset {
        0 => POINTS - 1,
        _ => usize::try_from(offset / step).ok()? - 1,
    };
    let start = second - step * (point as i64 + 1);
    Some((start * MILLIS, point))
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
#[path = "../../../../tests/unit/core/backtest/ohlc_candles.rs"]
mod tests;

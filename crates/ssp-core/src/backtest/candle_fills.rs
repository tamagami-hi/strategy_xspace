use crate::archive::chain::columns::Side;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::candles::path::{POINTS, Point};
use crate::candles::path_day::POINT_SECONDS;
use crate::candles::path_source::PathSource;
use crate::candles::read::ChainDay;
use crate::registry::key::Key;
use crate::registry::table::Registry;
use crate::results::candles::{CandleFills, CandlePoint, FillCandle, FillFrame};
use crate::results::fills::Fill;
use std::collections::BTreeMap;
use time::Date;

const MILLIS: i64 = 1_000;
const FRAMES: [FillFrame; POINTS] = [
    FillFrame::Open,
    FillFrame::Extreme1,
    FillFrame::Extreme2,
    FillFrame::Close,
];

pub(super) fn fill_candles(
    source: &PathSource,
    registry: &Registry,
    fills: &[Fill],
) -> CandleFills {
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
        found.extend(
            day_fills
                .into_iter()
                .filter_map(|fill| candle_of(source, registry, &day, fill)),
        );
    }
    CandleFills { fills: found }
}

fn candle_of(
    source: &PathSource,
    registry: &Registry,
    day: &ChainDay,
    fill: &Fill,
) -> Option<FillCandle> {
    let (minute_start, point) = frame_of(fill.ts)?;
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
    })
}

fn frame_of(ts: i64) -> Option<(i64, usize)> {
    let second = ts.checked_div(MILLIS)?;
    let step = i64::try_from(POINT_SECONDS).ok()?;
    let offset = second.rem_euclid(step * POINTS as i64);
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

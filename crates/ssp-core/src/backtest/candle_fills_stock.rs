use super::candle_fills::{
    Marks, by_day, candle_dates, candle_of, crossings, floors, frame_of, named, togethers,
    used_point,
};
use crate::archive::chain::columns::Side;
use crate::candles::path_day::FrameGrid;
use crate::candles::read::ChainDay;
use crate::candles::stock_matrix::{Minutes, StockMinutes};
use crate::candles::stock_source::StockSource;
use crate::registry::key::Key;
use crate::registry::table::Registry;
use crate::results::candles::{CandleFills, FillCandle};
use crate::results::daily::DailyRow;
use crate::results::events::Event;
use crate::results::fills::Fill;

struct Day {
    minutes: Option<StockMinutes>,
    chain: Option<ChainDay>,
    grid: FrameGrid,
}

pub(super) fn stock_fill_candles(
    source: &StockSource,
    registry: &Registry,
    (fills, days): (&[Fill], &[DailyRow]),
    events: &[Event],
) -> CandleFills {
    let crossed = crossings(events);
    let floored = floors(events);
    let together = togethers(events);
    let on_candles = candle_dates(days);
    let mut found = Vec::new();
    for (date, day_fills) in by_day(fills) {
        if !on_candles.contains(&date) {
            continue;
        }
        let needs = source.needs();
        let day = Day {
            minutes: (needs.equity || needs.futures)
                .then(|| source.bar_day(date).ok())
                .flatten()
                .map(|(bars, _)| bars),
            chain: source.read_chain(date).ok().flatten(),
            grid: source.grid_on(date),
        };
        let marks = (&crossed, &floored, &together);
        found.extend(
            day_fills
                .into_iter()
                .filter_map(|fill| candle_of_stock(source, registry, &day, fill, marks)),
        );
    }
    CandleFills { fills: found }
}

fn candle_of_stock(
    source: &StockSource,
    registry: &Registry,
    day: &Day,
    fill: &Fill,
    marks: Marks<'_>,
) -> Option<FillCandle> {
    let minutes = day.minutes.as_ref();
    let candles = match registry.key(fill.security_id)? {
        Key::StockOption { .. } => {
            return candle_of(source.chain()?, registry, day.chain.as_ref()?, fill, marks);
        }
        Key::Stock { .. } => minutes?.equity.as_ref()?,
        Key::StockFuture { expiry, .. } => held_future(minutes?, *expiry)?,
        _ => return None,
    };
    let grid = day.grid;
    let (minute_start, point) = frame_of(grid, fill.ts)?;
    let start = u64::try_from(minute_start).ok()?;
    let cell = candles.get(&start)?;
    let used = used_point(source.order(), (point, Side::Call), fill, marks.2)?;
    named(grid, fill, (minute_start, point), (cell, used), marks)
}

fn held_future(minutes: &StockMinutes, expiry: time::Date) -> Option<&Minutes> {
    minutes
        .futures
        .iter()
        .find(|(held, _)| *held == expiry)
        .map(|(_, candles)| candles)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_candles.rs"]
mod tests;

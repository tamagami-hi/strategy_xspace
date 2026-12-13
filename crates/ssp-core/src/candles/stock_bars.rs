use crate::candles::built::{Built, PartialBar, merged};
use crate::candles::frame::Cell;
use crate::candles::names::{Place, Timeframe};
use crate::candles::path_day::FrameGrid;
use crate::candles::stock_matrix::{Minutes, StockMinutes};
use std::collections::{BTreeMap, BTreeSet};

const MILLIS: u64 = 1_000;
const MINUTE: u64 = 60;

pub fn stock_bars(
    minutes: &StockMinutes,
    held: &BTreeSet<u64>,
    (timeframe, close): (Timeframe, Option<u64>),
    from: Place,
) -> (StockMinutes, Built) {
    let grid = FrameGrid::of(timeframe).closing_at(close);
    let open = |start_ms: u64| close.is_none_or(|close| start_ms / MILLIS < close);
    let bars_of = |minutes: &Minutes| -> Minutes {
        let mut bars: BTreeMap<u64, Vec<&Cell>> = BTreeMap::new();
        for (start_ms, cell) in minutes.iter().filter(|(start_ms, _)| open(**start_ms)) {
            let start = grid.bar_start(start_ms / MILLIS) * MILLIS;
            bars.entry(start).or_default().push(cell);
        }
        bars.into_iter()
            .map(|(start, cells)| (start, merged(cells.into_iter())))
            .collect()
    };
    let starts: BTreeSet<u64> = held
        .iter()
        .filter(|start_ms| open(**start_ms))
        .map(|start_ms| grid.bar_start(start_ms / MILLIS))
        .collect();
    let partial = starts
        .into_iter()
        .filter_map(|start| {
            let missing_ms: Vec<u64> = (0..grid.length(start) / MINUTE)
                .map(|minute| (start + minute * MINUTE) * MILLIS)
                .filter(|ms| !held.contains(ms))
                .collect();
            (!missing_ms.is_empty()).then_some(PartialBar {
                start_ms: start * MILLIS,
                missing_ms,
            })
        })
        .collect();
    let bars = StockMinutes {
        equity: minutes.equity.as_ref().map(bars_of),
        futures: minutes
            .futures
            .iter()
            .map(|(expiry, minutes)| (*expiry, bars_of(minutes)))
            .collect(),
        futures_exchange: minutes.futures_exchange,
    };
    let built = Built {
        from,
        partial,
        minute_spots: Vec::new(),
    };
    (bars, built)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/stock_bars.rs"]
mod tests;

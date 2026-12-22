use super::candle_fills::{Marks, candle_of, frame_of, named, used_point};
use crate::archive::chain::columns::Side;
use crate::candles::cells::CandleCells;
use crate::candles::path_source::Walked;
use crate::candles::stock_matrix::{Minutes, StockMinutes};
use crate::instrument::Kind;
use crate::results::candles::FillCandle;
use crate::results::fills::Fill;

pub(super) fn candle_of_stock(
    (cells, walked): (&CandleCells, Walked),
    fill: &Fill,
    marks: Marks<'_>,
) -> Option<FillCandle> {
    let CandleCells::Stock {
        minutes,
        chain,
        grid,
    } = cells
    else {
        return None;
    };
    let minutes = minutes.as_ref();
    let candles = match fill.key.kind() {
        Kind::Sopt => {
            let read = (walked.grid, walked.path);
            return candle_of(read, chain.as_ref()?, fill, marks);
        }
        Kind::Eq => minutes?.equity.as_ref()?,
        Kind::Sfut => held_future(minutes?, fill.key.expiry()?)?,
        _ => return None,
    };
    let grid = *grid;
    let (minute_start, point) = frame_of(grid, fill.ts)?;
    let start = u64::try_from(minute_start).ok()?;
    let cell = candles.get(&start)?;
    let used = used_point(walked.path, (point, Side::Call), fill, marks.2)?;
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

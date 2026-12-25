use crate::candles::calendar::{CandleDate, stock_days};
use crate::candles::equity::equity_place;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::read::{CandleDay, Rows, read_candles};
use crate::candles::replay_day::equity_symbol;
use crate::candles::share_scale::ShareScale;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::path::{Path, PathBuf};
use time::Date;

const EQUITY_KIND: &str = "equity";
const FUTURE_KIND: &str = "future";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockPrices {
    root: PathBuf,
    symbol: String,
    exchange: Exchange,
    equity: Vec<Date>,
    futures: Vec<Date>,
    share: Option<ShareScale>,
}

impl StockPrices {
    pub fn of(root: &Path, symbol: &str) -> Option<Self> {
        let exchange = exchange_of(UnderlyingKind::Stock, symbol)?;
        let days = stock_days(root, symbol).ok()?.days;
        let held = |keep: fn(&CandleDate) -> bool| {
            days.iter()
                .filter(|day| keep(day))
                .map(|day| day.date)
                .collect()
        };
        Some(Self {
            root: root.to_path_buf(),
            symbol: symbol.to_string(),
            exchange,
            equity: held(|day| day.spot),
            futures: held(|day| day.futures),
            share: None,
        })
    }

    pub fn with_share(self, share: Option<ShareScale>) -> Self {
        Self { share, ..self }
    }

    pub fn last_before(&self, date: Date, second: u64) -> Option<i64> {
        let equity = latest(&self.equity, date, |on| self.equity_close(on, date, second));
        equity.or_else(|| {
            latest(&self.futures, date, |on| {
                self.future_close(on, date, second)
            })
        })
    }

    fn equity_close(&self, on: Date, date: Date, second: u64) -> Option<i64> {
        let symbol = equity_symbol(self.exchange, &self.symbol);
        let asked = [symbol.clone()];
        let place = equity_place(self.exchange, on);
        let day = read_candles(&self.root, &place, Rows::Symbols(&asked)).ok()?;
        let cell = day.cell_of(&symbol)?;
        let row = day.rows[cell];
        let is_equity = day.header.instruments[row].kind == EQUITY_KIND;
        let held = last_close(&day, cell, limit(on, date, second)).filter(|_| is_equity)?;
        let frames = day.reading.frames.iter();
        let opens =
            frames.filter_map(|frame| Some((frame.timestamp_ms, frame.cells[cell].open()?)));
        let scale = match &self.share {
            Some(share) => share.on(on, opens).ok()?,
            None => None,
        };
        Some(scale.map_or(held, |scale| scale.traded.price(held)))
    }

    fn future_close(&self, on: Date, date: Date, second: u64) -> Option<i64> {
        let place = self.futures_place(on)?;
        let day = read_candles(&self.root, &place, Rows::All).ok()?;
        let mut futures: Vec<(Date, usize)> = day
            .rows
            .iter()
            .enumerate()
            .filter_map(|(cell, row)| {
                let instrument = &day.header.instruments[*row];
                let expiry = instrument
                    .expiry
                    .filter(|expiry| instrument.kind == FUTURE_KIND && *expiry >= on)?;
                Some((expiry, cell))
            })
            .collect();
        futures.sort_unstable();
        let until = limit(on, date, second);
        futures
            .into_iter()
            .find_map(|(_, cell)| last_close(&day, cell, until))
    }

    fn futures_place(&self, on: Date) -> Option<Place> {
        let own = std::iter::once(self.exchange);
        let others = Exchange::ALL
            .into_iter()
            .filter(|held| *held != self.exchange);
        own.chain(others)
            .map(|exchange| Place {
                timeframe: Timeframe::MINUTE,
                segment: Segment::Futures,
                exchange,
                folder: Some(folder_name(&self.symbol)),
                date: on,
            })
            .find(|place| self.root.join(place.relative()).is_file())
    }
}

fn latest(dates: &[Date], date: Date, close: impl Fn(Date) -> Option<i64>) -> Option<i64> {
    let earlier = dates.iter().rev().filter(|on| **on <= date);
    earlier.copied().find_map(close)
}

fn limit(on: Date, date: Date, second: u64) -> Option<u64> {
    (on == date).then_some(second)
}

fn last_close(day: &CandleDay, cell: usize, until: Option<u64>) -> Option<i64> {
    let frames = day.reading.frames.iter().enumerate().rev();
    frames
        .filter(|(frame, _)| until.is_none_or(|second| day.close_second(*frame) <= second))
        .find_map(|(_, frame)| frame.cells[cell].close())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/stock_price.rs"]
mod tests;

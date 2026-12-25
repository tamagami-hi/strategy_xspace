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
        self.known_before(date, second).ok().flatten()
    }

    pub fn known_before(&self, date: Date, second: u64) -> Result<Option<i64>, String> {
        for on in self.equity.iter().rev().filter(|on| **on <= date) {
            if let Some(close) = self.equity_close(*on, date, second)? {
                return Ok(Some(close));
            }
        }
        let futures = latest(&self.futures, date, |on| {
            Some((on, self.future_close(on, date, second)?.1))
        });
        let split = futures.and_then(|(on, _)| self.share.as_ref()?.crossed(on, date));
        match futures.zip(split) {
            Some(((on, _), split)) => Err(format!(
                "{}: its last price is its future's of {on}, before its {}",
                split.symbol,
                split.words()
            )),
            None => Ok(futures.map(|(_, close)| close)),
        }
    }

    fn equity_close(&self, on: Date, date: Date, second: u64) -> Result<Option<i64>, String> {
        let Some((held, opens)) = self.held_close(on, limit(on, date, second)) else {
            return Ok(None);
        };
        let Some(share) = &self.share else {
            return Ok(Some(held));
        };
        let beside = || self.future_close(date, date, second);
        if let Some(carried) = share.carried((on, held), date, beside) {
            return carried.map(Some);
        }
        let scale = share.on(on, opens.into_iter());
        let scale = scale.map_err(|error| error.to_string())?;
        Ok(Some(scale.map_or(held, |scale| scale.traded.price(held))))
    }

    fn held_close(&self, on: Date, until: Option<u64>) -> Option<(i64, Vec<(u64, i64)>)> {
        let symbol = equity_symbol(self.exchange, &self.symbol);
        let asked = [symbol.clone()];
        let place = equity_place(self.exchange, on);
        let day = read_candles(&self.root, &place, Rows::Symbols(&asked)).ok()?;
        let cell = day.cell_of(&symbol)?;
        let row = day.rows[cell];
        let is_equity = day.header.instruments[row].kind == EQUITY_KIND;
        let held = last_close(&day, cell, until).filter(|_| is_equity)?;
        let frames = day.reading.frames.iter();
        let opens =
            frames.filter_map(|frame| Some((frame.timestamp_ms, frame.cells[cell].open()?)));
        Some((held, opens.collect()))
    }

    fn future_close(&self, on: Date, date: Date, second: u64) -> Option<(Date, i64)> {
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
            .find_map(|(expiry, cell)| Some((expiry, last_close(&day, cell, until)?)))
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

fn latest<T>(dates: &[Date], date: Date, close: impl Fn(Date) -> Option<T>) -> Option<T> {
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

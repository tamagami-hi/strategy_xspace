use crate::archive::layout::Underlying;
use crate::archive::matrix::day::MatrixDay;
use crate::backtest::input::DAY_BUDGET_BYTES;
use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::path::PathOrder;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::{PathDayError, PathSource, Walked};
use crate::candles::read::{CandleDay, ChainDay, Rows, read_candles};
use crate::candles::replay_day::equity_symbol;
use crate::candles::stock_matrix::{Minutes, StockMinutes, walked_matrix};
use crate::candles::stock_traded::StockTraded;
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens, within_budget};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::path::PathBuf;
use time::Date;

const EQUITY_KIND: &str = "equity";
const FUTURE_KIND: &str = "future";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StockNeeds {
    pub equity: bool,
    pub futures: bool,
    pub options: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockSource {
    root: PathBuf,
    symbol: String,
    exchange: Exchange,
    order: PathOrder,
    needs: StockNeeds,
    chain: Option<PathSource>,
    traded: bool,
    day_budget_bytes: usize,
}

impl StockSource {
    pub fn new(root: PathBuf, symbol: &str, order: PathOrder, needs: StockNeeds) -> Option<Self> {
        let chain = match needs.options {
            true => {
                let underlying = Underlying::from_name(symbol)?;
                Some(PathSource::of_stock(root.clone(), underlying, order).ok()?)
            }
            false => None,
        };
        Some(Self {
            root,
            symbol: symbol.to_string(),
            exchange: exchange_of(UnderlyingKind::Stock, symbol)?,
            order,
            needs,
            chain,
            traded: false,
            day_budget_bytes: DAY_BUDGET_BYTES,
        })
    }

    pub fn with_chain(self, configured: impl FnOnce(PathSource) -> PathSource) -> Self {
        Self {
            chain: self.chain.map(configured),
            ..self
        }
    }

    pub fn with_traded(self, traded: bool) -> Self {
        Self { traded, ..self }
    }

    pub fn chain(&self) -> Option<&PathSource> {
        self.chain.as_ref()
    }

    pub fn with_budget(self, day_budget_bytes: usize) -> Self {
        Self {
            day_budget_bytes,
            ..self
        }
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    pub fn needs(&self) -> StockNeeds {
        self.needs
    }

    pub fn grid(&self) -> FrameGrid {
        FrameGrid::MINUTE
    }

    pub fn order(&self) -> PathOrder {
        self.order
    }

    pub fn equity_place(&self, date: Date) -> Place {
        place(Segment::Equity, self.exchange, None, date)
    }

    pub fn futures_place(&self, date: Date) -> Place {
        let first = place(Segment::Futures, self.exchange, Some(&self.symbol), date);
        let others = Exchange::ALL
            .into_iter()
            .filter(|other| *other != self.exchange)
            .map(|other| place(Segment::Futures, other, Some(&self.symbol), date));
        std::iter::once(first.clone())
            .chain(others)
            .find(|held| self.root.join(held.relative()).is_file())
            .unwrap_or(first)
    }

    pub fn minutes(&self, date: Date) -> Result<StockMinutes, PathDayError> {
        let equity = match self.needs.equity {
            true => Some(self.equity(date)?),
            false => None,
        };
        let (futures, futures_exchange) = match self.needs.futures {
            true => (self.futures(date)?, Some(self.futures_place(date).exchange)),
            false => (Vec::new(), None),
        };
        Ok(StockMinutes {
            equity,
            futures,
            futures_exchange,
        })
    }

    fn equity(&self, date: Date) -> Result<Minutes, PathDayError> {
        let place = self.equity_place(date);
        let symbol = equity_symbol(self.exchange, &self.symbol);
        let missing = || PathDayError::NoEquity {
            symbol: symbol.clone(),
            date,
        };
        if !self.root.join(place.relative()).is_file() {
            return Err(missing());
        }
        let asked = [symbol.clone()];
        let day =
            read_candles(&self.root, &place, Rows::Symbols(&asked)).map_err(refused(&place))?;
        let row = day
            .cell_of(&symbol)
            .filter(|row| day.header.instruments[day.rows[*row]].kind == EQUITY_KIND)
            .ok_or_else(missing)?;
        Ok(minutes_of(&day, row))
    }

    fn futures(&self, date: Date) -> Result<Vec<(Date, Minutes)>, PathDayError> {
        let place = self.futures_place(date);
        if !self.root.join(place.relative()).is_file() {
            return Err(PathDayError::NoFutures {
                name: self.symbol.clone(),
                date,
            });
        }
        let day = read_candles(&self.root, &place, Rows::All).map_err(refused(&place))?;
        let mut futures: Vec<(Date, Minutes)> = day
            .rows
            .iter()
            .enumerate()
            .filter_map(|(cell, row)| {
                let instrument = &day.header.instruments[*row];
                let expiry = instrument
                    .expiry
                    .filter(|expiry| instrument.kind == FUTURE_KIND && *expiry >= date)?;
                Some((expiry, minutes_of(&day, cell)))
            })
            .collect();
        futures.sort_by_key(|(expiry, _)| *expiry);
        Ok(futures)
    }

    pub fn walk(&self, date: Date, minutes: &StockMinutes) -> SourceDays {
        let walked = Walked {
            iv: None,
            grid: self.grid(),
        };
        SourceDays::new(date, None, vec![self.matrix(date, minutes)]).with_walked(walked)
    }

    fn matrix(&self, date: Date, minutes: &StockMinutes) -> MatrixDay {
        walked_matrix(date, &self.symbol, minutes, self.order, self.grid())
    }

    pub fn read_chain(&self, date: Date) -> Result<Option<ChainDay>, PathDayError> {
        self.chain
            .as_ref()
            .map(|chain| chain.read(date))
            .transpose()
    }

    fn walked(&self, date: Date) -> Result<SourceDays, PathDayError> {
        let minutes = match self.needs.equity || self.needs.futures {
            true => Some(self.minutes(date)?),
            false => None,
        };
        let matrices = minutes
            .iter()
            .map(|minutes| self.matrix(date, minutes))
            .collect();
        let walked = match (&self.chain, self.read_chain(date)?) {
            (Some(chain), Some(day)) => chain.walk_beside(&day, matrices),
            _ => {
                let walked = Walked {
                    iv: None,
                    grid: self.grid(),
                };
                SourceDays::new(date, None, matrices).with_walked(walked)
            }
        };
        Ok(match minutes.filter(|_| self.traded) {
            Some(minutes) => walked.with_stock_traded(StockTraded::of(&self.symbol, &minutes)),
            None => walked,
        })
    }
}

fn minutes_of(day: &CandleDay, cell: usize) -> Minutes {
    day.reading
        .frames
        .iter()
        .map(|frame| (frame.timestamp_ms, frame.cells[cell]))
        .filter(|(_, cell)| cell.exists())
        .collect()
}

fn refused(place: &Place) -> impl Fn(CandleFileError) -> PathDayError + '_ {
    move |error| PathDayError::Refused {
        file: place.relative().display().to_string(),
        error,
    }
}

fn place(segment: Segment, exchange: Exchange, name: Option<&str>, date: Date) -> Place {
    Place {
        timeframe: Timeframe::MINUTE,
        segment,
        exchange,
        folder: name.map(folder_name),
        date,
    }
}

impl Opens for StockSource {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let walked = self.walked(date)?;
        within_budget(walked.heap_bytes(), self.day_budget_bytes)?;
        Ok(walked)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/stock_source.rs"]
mod tests;

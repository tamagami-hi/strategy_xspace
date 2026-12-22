use crate::archive::layout::Underlying;
use crate::archive::matrix::day::MatrixDay;
use crate::backtest::input::DAY_BUDGET_BYTES;
use crate::candles::built::Built;
use crate::candles::cells::CandleCells;
use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::path::PathOrder;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::{PathDayError, PathSource, Walked};
use crate::candles::read::{CandleDay, ChainDay, Rows, read_candles};
use crate::candles::replay_day::equity_symbol;
use crate::candles::stock_bars::stock_bars;
use crate::candles::stock_matrix::{Minutes, StockMinutes, walked_matrix};
use crate::candles::stock_traded::StockTraded;
use crate::candles::stock_vix::CandleVix;
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens, unix_second, within_budget};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::tables::{InstrumentKind, SessionRow, session_for};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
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
    vix: bool,
    timeframe: Timeframe,
    sessions: Arc<[SessionRow]>,
    day_budget_bytes: usize,
}

impl StockSource {
    pub fn new(root: PathBuf, symbol: &str, order: PathOrder, needs: StockNeeds) -> Option<Self> {
        let chain = match needs.options {
            true => {
                let underlying = Underlying::of_tradingsymbol(symbol)?;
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
            vix: false,
            timeframe: Timeframe::MINUTE,
            sessions: Arc::from([]),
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

    pub fn with_vix(self, vix: bool) -> Self {
        Self { vix, ..self }
    }

    pub fn at(self, timeframe: Timeframe) -> Self {
        Self { timeframe, ..self }
    }

    pub fn with_sessions(self, sessions: Arc<[SessionRow]>) -> Self {
        Self { sessions, ..self }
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
        FrameGrid::of(self.timeframe)
    }

    pub fn grid_on(&self, date: Date) -> FrameGrid {
        self.grid().closing_at(self.close_on(date))
    }

    fn close_on(&self, date: Date) -> Option<u64> {
        let kind = match self.needs {
            StockNeeds { options: true, .. } => InstrumentKind::StockOption,
            StockNeeds { futures: true, .. } => InstrumentKind::StockFuture,
            _ => InstrumentKind::Equity,
        };
        let row = session_for(&self.sessions, self.exchange, kind, date)?;
        Some(unix_second(date, row.close_for(kind, None, date)))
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
        Ok(self.files(date)?.0)
    }

    pub fn bar_day(&self, date: Date) -> Result<(StockMinutes, Option<Built>), PathDayError> {
        let (minutes, held) = self.files(date)?;
        Ok(match self.built(date, &minutes, &held) {
            Some((bars, built)) => (bars, Some(built)),
            None => (minutes, None),
        })
    }

    fn built(
        &self,
        date: Date,
        minutes: &StockMinutes,
        held: &BTreeSet<u64>,
    ) -> Option<(StockMinutes, Built)> {
        let from = match self.needs.equity {
            true => self.equity_place(date),
            false => self.futures_place(date),
        };
        let at = (self.timeframe, self.close_on(date));
        (self.timeframe != Timeframe::MINUTE).then(|| stock_bars(minutes, held, at, from))
    }

    fn files(&self, date: Date) -> Result<(StockMinutes, BTreeSet<u64>), PathDayError> {
        let mut held = BTreeSet::new();
        let equity = match self.needs.equity {
            true => Some(self.equity(date, &mut held)?),
            false => None,
        };
        let (futures, futures_exchange) = match self.needs.futures {
            true => (
                self.futures(date, &mut held)?,
                Some(self.futures_place(date).exchange),
            ),
            false => (Vec::new(), None),
        };
        let minutes = StockMinutes {
            equity,
            futures,
            futures_exchange,
        };
        Ok((minutes, held))
    }

    fn equity(&self, date: Date, held: &mut BTreeSet<u64>) -> Result<Minutes, PathDayError> {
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
        held.extend(frames_of(&day));
        Ok(minutes_of(&day, row))
    }

    fn futures(
        &self,
        date: Date,
        held: &mut BTreeSet<u64>,
    ) -> Result<Vec<(Date, Minutes)>, PathDayError> {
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
        held.extend(frames_of(&day));
        Ok(futures)
    }

    pub fn walk(&self, date: Date, minutes: &StockMinutes) -> SourceDays {
        let walked = Walked {
            iv: None,
            grid: self.grid_on(date),
            path: self.order,
        };
        SourceDays::new(date, None, vec![self.matrix(date, minutes)]).with_walked(walked)
    }

    fn matrix(&self, date: Date, minutes: &StockMinutes) -> MatrixDay {
        walked_matrix(date, &self.symbol, minutes, self.order, self.grid_on(date))
    }

    pub fn read_chain(&self, date: Date) -> Result<Option<ChainDay>, PathDayError> {
        self.chain
            .as_ref()
            .map(|chain| chain.read(date))
            .transpose()
    }

    fn walked(&self, date: Date) -> Result<SourceDays, PathDayError> {
        let read = match self.needs.equity || self.needs.futures {
            true => Some(self.files(date)?),
            false => None,
        };
        let built = read
            .as_ref()
            .and_then(|(minutes, held)| self.built(date, minutes, held));
        let (bars, built) = match built {
            Some((bars, built)) => (Some(bars), Some(built)),
            None => (None, None),
        };
        let read = read.map(|(minutes, _)| minutes);
        let matrices = bars
            .as_ref()
            .or(read.as_ref())
            .map(|minutes| self.matrix(date, minutes))
            .into_iter()
            .collect();
        let chain_day = self.read_chain(date)?;
        let walked = match (&self.chain, &chain_day) {
            (Some(chain), Some(day)) => chain.walk_beside(day, matrices),
            _ => {
                let walked = Walked {
                    iv: None,
                    grid: self.grid_on(date),
                    path: self.order,
                };
                let days = SourceDays::new(date, None, matrices).with_walked(walked);
                match built {
                    Some(built) => days.with_built(built),
                    None => days,
                }
            }
        };
        let walked = match self.traded {
            true => walked.with_stock_traded(self.traded_on(date, read.as_ref())),
            false => walked,
        };
        let walked = match self.vix {
            true => walked.with_candle_vix(self.india_vix(date)?),
            false => walked,
        };
        Ok(walked.with_candle_cells(CandleCells::Stock {
            minutes: bars.or(read),
            chain: chain_day,
            grid: self.grid_on(date),
        }))
    }

    fn traded_on(&self, date: Date, read: Option<&StockMinutes>) -> StockTraded {
        let traded = StockTraded::of(&self.symbol, read.unwrap_or(&StockMinutes::default()));
        if self.needs.equity {
            return traded;
        }
        match self.equity(date, &mut BTreeSet::new()) {
            Ok(minutes) => traded.with_equity(&minutes),
            Err(PathDayError::NoEquity { symbol, date }) => traded.with_unread(format!(
                "no {symbol} candle in the EQUITY file of {date}, whose minute volume a stock's spot VWAP and bar volume read"
            )),
            Err(error) => traded.with_unread(error.to_string()),
        }
    }

    fn india_vix(&self, date: Date) -> Result<CandleVix, PathDayError> {
        let read = (self.timeframe, self.close_on(date));
        let vix = CandleVix::read(&self.root, date, read, self.order)?;
        Ok(vix.unwrap_or_default())
    }
}

fn frames_of(day: &CandleDay) -> impl Iterator<Item = u64> + '_ {
    day.reading.frames.iter().map(|frame| frame.timestamp_ms)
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

use super::StockSource;
use super::settlement::Settlement;
use crate::candles::built::Built;
use crate::candles::cells::CandleCells;
use crate::candles::path_source::{PathDayError, Walked};
use crate::candles::read::ChainDay;
use crate::candles::share_scale::DayScale;
use crate::candles::stock_matrix::StockMinutes;
use crate::candles::stock_traded::StockTraded;
use crate::candles::stock_vix::CandleVix;
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens, within_budget};
use std::collections::BTreeSet;
use time::Date;

#[derive(Debug)]
pub struct StockRead {
    pub minutes: Option<StockMinutes>,
    pub bars: Option<(StockMinutes, Built)>,
    pub chain: Option<ChainDay>,
    pub spot_unread: Option<String>,
    pub settlement: Option<Settlement>,
    pub scale: Option<DayScale>,
}

impl StockSource {
    pub fn read_day(&self, date: Date) -> Result<StockRead, PathDayError> {
        let read = match self.needs.equity || self.needs.futures {
            true => Some(self.files(date)?),
            false => None,
        };
        let bars = read
            .as_ref()
            .and_then(|files| self.built(date, &files.minutes, &files.held));
        let settlement = match &read {
            Some(files) => Settlement::waiting(self, date, (&files.minutes, &files.held)),
            None => None,
        };
        let (minutes, spot_unread, scale) = match read {
            Some(files) => (Some(files.minutes), files.spot_unread, files.scale),
            None => (None, None, None),
        };
        let chain = self.read_chain(date)?;
        Ok(StockRead {
            scale: scale.or(chain.as_ref().and_then(|chain| chain.scale)),
            minutes,
            bars,
            chain,
            spot_unread,
            settlement,
        })
    }

    pub fn opened(&self, date: Date, read: StockRead) -> Result<SourceDays, ClockError> {
        let StockRead {
            minutes: read,
            bars,
            chain: chain_day,
            spot_unread,
            settlement,
            scale,
        } = read;
        let (bars, built) = match bars {
            Some((bars, built)) => (Some(bars), Some(built)),
            None => (None, None),
        };
        let matrices = bars
            .as_ref()
            .or(read.as_ref())
            .map(|minutes| self.matrix(date, minutes))
            .into_iter()
            .collect();
        let walked = match (&self.chain, &chain_day) {
            (Some(chain), Some(day)) => chain.walk_beside(day, matrices),
            _ => {
                let walked = Walked {
                    iv: None,
                    entry_iv: None,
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
            true => walked.with_candle_vix(self.india_vix(date).map_err(ClockError::from)?),
            false => walked,
        };
        let walked = walked
            .with_spot_unread(spot_unread)
            .with_share_scale(scale)
            .with_settlement(settlement);
        let walked = walked.with_candle_cells(CandleCells::Stock {
            minutes: bars.or(read),
            chain: chain_day,
            grid: self.grid_on(date),
        });
        within_budget(walked.heap_bytes(), self.day_budget_bytes)?;
        Ok(walked)
    }

    fn traded_on(&self, date: Date, read: Option<&StockMinutes>) -> StockTraded {
        let traded = StockTraded::of(&self.symbol, read.unwrap_or(&StockMinutes::default()));
        if self.needs.equity || read.is_some_and(|read| read.equity.is_some()) {
            return traded;
        }
        match self.equity(date, &mut BTreeSet::new()) {
            Ok(cash) => traded.with_equity(&cash.minutes.unwrap_or_default()),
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

impl Opens for StockSource {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let read = self.read_day(date)?;
        self.opened(date, read)
    }
}

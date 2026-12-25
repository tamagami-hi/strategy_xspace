use super::{EQUITY_KIND, StockSource, frames_of, minutes_of, refused};
use crate::candles::path_source::PathDayError;
use crate::candles::read::{Rows, read_candles};
use crate::candles::replay_day::equity_symbol;
use crate::candles::share_scale::DayScale;
use crate::candles::stock_matrix::Minutes;
use std::collections::BTreeSet;
use time::Date;

#[derive(Default)]
pub(super) struct Cash {
    pub(super) minutes: Option<Minutes>,
    pub(super) unread: Option<String>,
    pub(super) scale: Option<DayScale>,
}

impl StockSource {
    pub(super) fn cash_beside(&self, date: Date) -> Result<Cash, PathDayError> {
        match self.cash {
            true => self.equity_beside(date),
            false => Ok(Cash::default()),
        }
    }

    pub(super) fn equity_beside(&self, date: Date) -> Result<Cash, PathDayError> {
        let unread = |why: String| Cash {
            unread: Some(why),
            ..Cash::default()
        };
        match self.equity(date, &mut BTreeSet::new()) {
            Ok(cash) => Ok(cash),
            Err(PathDayError::NoEquity { symbol, date }) => {
                let why = format!(
                    "no {symbol} candle in the EQUITY file of {date}, whose price is the stock's spot"
                );
                Ok(unread(why))
            }
            Err(error) if error.is_failure() || error.is_two_scales() => Err(error),
            Err(error) => Ok(unread(error.to_string())),
        }
    }

    pub(super) fn equity(
        &self,
        date: Date,
        held: &mut BTreeSet<u64>,
    ) -> Result<Cash, PathDayError> {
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
        self.scaled(date, minutes_of(&day, row))
    }

    fn scaled(&self, date: Date, minutes: Minutes) -> Result<Cash, PathDayError> {
        let opens = minutes
            .iter()
            .filter_map(|(start, cell)| Some((*start, cell.open()?)));
        let scale = match &self.share {
            Some(share) => share.on(date, opens)?,
            None => None,
        };
        let minutes = match scale {
            Some(scale) => minutes
                .iter()
                .map(|(start, cell)| (*start, scale.traded.cell(cell)))
                .collect(),
            None => minutes,
        };
        Ok(Cash {
            minutes: Some(minutes),
            unread: None,
            scale,
        })
    }
}

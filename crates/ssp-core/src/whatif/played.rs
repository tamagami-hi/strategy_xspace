use crate::archive::chain::columns::{PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::candles::frame::Cell;
use crate::candles::replay_day::CandleReplayDay;
use crate::whatif::cut::Prices;
use crate::whatif::spot::MINUTE;
use time::Date;

const PAISE: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Closes {
    pub index: Option<f64>,
    pub vix: Option<f64>,
}

pub trait PlayedDay {
    fn date(&self) -> Date;
    fn expiry(&self) -> Option<Date>;
    fn opened(&self, open: u64) -> Option<f64>;
    fn closes(&self, ends: u64) -> Closes;
    fn traded(&self, open: u64, ends: u64) -> Option<Prices>;
}

pub(crate) fn rupees(paise: Option<i64>) -> Option<f64> {
    paise
        .filter(|paise| *paise > 0)
        .map(|paise| paise as f64 / PAISE)
}

pub(crate) fn strikes(paise: &[i64]) -> Vec<f64> {
    paise.iter().map(|strike| *strike as f64 / PAISE).collect()
}

fn candle_at(day: &CandleReplayDay, ends: u64) -> Option<usize> {
    let whole = day.step_seconds() == MINUTE;
    let last = day.closed_by(ends).filter(|_| whole);
    last.filter(|frame| day.second(*frame) == ends)
}

impl PlayedDay for CandleReplayDay {
    fn date(&self) -> Date {
        self.days().date()
    }

    fn expiry(&self) -> Option<Date> {
        Self::expiry(self)
    }

    fn opened(&self, open: u64) -> Option<f64> {
        rupees(self.spot(candle_at(self, open + MINUTE)?).open())
    }

    fn closes(&self, ends: u64) -> Closes {
        let Some(frame) = candle_at(self, ends) else {
            return Closes::default();
        };
        Closes {
            index: rupees(self.spot(frame).close()),
            vix: rupees(self.vix(frame).close()),
        }
    }

    fn traded(&self, _: u64, ends: u64) -> Option<Prices> {
        let frame = candle_at(self, ends).filter(|_| self.has_chain())?;
        let price = |cell: Cell| {
            cell.volume().filter(|traded| *traded > 0)?;
            rupees(cell.close())
        };
        let side = |side| {
            let places = 0..self.strikes().len();
            places
                .map(|at| self.leg(frame, side, at).and_then(price))
                .collect()
        };
        Some(Prices {
            strikes: strikes(self.strikes()),
            calls: side(Side::Call),
            puts: side(Side::Put),
        })
    }
}

fn second_at(day: &DayColumns, ends: u64) -> Option<usize> {
    let last = day.at_or_before(ends - 1);
    last.filter(|frame| day.second(*frame) >= ends - MINUTE)
}

impl PlayedDay for DayColumns {
    fn date(&self) -> Date {
        Self::date(self)
    }

    fn expiry(&self) -> Option<Date> {
        (!self.axis_untrusted()).then(|| self.expiry_date())
    }

    fn opened(&self, open: u64) -> Option<f64> {
        let first = self.first_from(open);
        let first = (first < self.len()).then_some(first)?;
        rupees(self.spot(first)).filter(|_| self.second(first) < open + MINUTE)
    }

    fn closes(&self, ends: u64) -> Closes {
        let Some(frame) = second_at(self, ends) else {
            return Closes::default();
        };
        Closes {
            index: rupees(self.spot(frame)),
            vix: rupees(self.vix(frame)),
        }
    }

    fn traded(&self, open: u64, ends: u64) -> Option<Prices> {
        let frame = second_at(self, ends)?;
        let began = ends - MINUTE;
        let before = second_at(self, began);
        let held = |side, strike: i64| {
            let before = before?;
            let at = self.strikes(before).binary_search(&strike).ok()?;
            Some(self.quantity(before, side, QuantityField::Volume, at))
        };
        let price = |side, at: usize| {
            let before = match began == open {
                true => 0,
                false => held(side, self.strikes(frame)[at])?,
            };
            let now = self.quantity(frame, side, QuantityField::Volume, at);
            let last = self.price(frame, side, PriceField::Ltp, at);
            rupees(last).filter(|_| now > before)
        };
        let side = |side| {
            let places = 0..self.width(frame);
            places.map(|at| price(side, at)).collect()
        };
        Some(Prices {
            strikes: strikes(self.strikes(frame)),
            calls: side(Side::Call),
            puts: side(Side::Put),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/played.rs"]
pub(crate) mod tests;

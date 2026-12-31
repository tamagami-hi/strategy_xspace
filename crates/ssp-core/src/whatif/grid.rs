use crate::whatif::form::Way;
use crate::whatif::here::{Here, Parts, Volatility, When};
use crate::whatif::needed::ways_of;
use crate::whatif::peak::Untold;
use crate::whatif::price::Contract;
use crate::whatif::spot::MINUTE;
use crate::whatif::typed::A_QUARTER;

pub const AHEAD: [u64; 6] = [0, 15, 30, 60, 90, 120];
pub const TIMES: [f64; 7] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0];
pub const LATER: [u64; 4] = [0, 30, 60, 120];
const THREE_O_CLOCK: u64 = 345 * MINUTE;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goes {
    pub yearly: f64,
    pub within: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Down {
    Time { goes: Option<Goes> },
    Volatility { later: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub legs: Vec<Contract>,
    pub levels: Vec<f64>,
    pub wanted: f64,
    pub down: Down,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub worth: f64,
    pub parts: Parts,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub second: u64,
    pub is_settlement: bool,
    pub times: Option<f64>,
    pub yearly: Option<f64>,
    pub cells: Vec<Result<Cell, Untold>>,
    pub needs: [Option<Result<f64, Untold>>; Way::ALL.len()],
}

impl Here<'_> {
    fn ends(&self) -> u64 {
        let hours = self.steps.known.hours();
        match self.steps.known.day().days_left {
            0 => hours.open + THREE_O_CLOCK,
            _ => hours.close,
        }
    }

    pub(super) fn is_there(&self, ahead: u64) -> bool {
        ahead == 0 || self.second() + ahead * MINUTE < self.ends()
    }

    pub(super) fn at(&self, ahead: u64, seen_ago: f64) -> When {
        When::At {
            second: self.second() + ahead * MINUTE,
            minutes: if ahead == 0 { seen_ago } else { ahead as f64 },
        }
    }

    fn gone_to(&self, goes: Goes, (from, second): (f64, u64)) -> Volatility {
        let left = |second: u64| self.moment(self.index(), second).tau;
        let now = left(self.second());
        let whole = now - left(self.second() + goes.within * MINUTE);
        let share = match whole > 0.0 {
            true => ((now - left(second)) / whole).min(1.0),
            false => 1.0,
        };
        Volatility::Own {
            yearly: from + share * (goes.yearly - from),
        }
    }

    fn row(
        &self,
        asked: &Asked,
        (when, volatility): (When, Volatility),
        times: Option<f64>,
    ) -> Result<Row, Untold> {
        let legs = asked.legs.as_slice();
        let strike = legs.first().ok_or(Untold::NoPrice)?.strike;
        let cell = |index: &f64| {
            let at = (*index, when);
            Ok(Cell {
                worth: self.worth(legs, at, volatility)?,
                parts: self.parts(legs, at, volatility)?,
            })
        };
        let needs = |way: Way| {
            let has = ways_of(legs).any(|its| its == way);
            has.then(|| self.needs(legs, asked.wanted, (when, volatility), way))
        };
        Ok(Row {
            second: match when {
                When::At { second, .. } => second,
                When::Settled => self.steps.behind.settles(),
            },
            is_settlement: when == When::Settled,
            times,
            yearly: self.yearly(strike, when, volatility),
            cells: asked.levels.iter().map(cell).collect(),
            needs: Way::ALL.map(needs),
        })
    }

    pub fn grid(&self, asked: &Asked) -> Result<Vec<Row>, Untold> {
        match asked.down {
            Down::Time { goes } => self.by_time(asked, goes),
            Down::Volatility { later } => self.by_volatility(asked, later),
        }
    }

    fn by_time(&self, asked: &Asked, goes: Option<Goes>) -> Result<Vec<Row>, Untold> {
        let strike = asked.legs.first().ok_or(Untold::NoPrice)?.strike;
        let own = self.yearly_now(strike).ok_or(Untold::NoSmile)?;
        let volatility = |second: u64| match goes {
            Some(goes) => self.gone_to(goes, (own, second)),
            None => Volatility::AS_IT_GOES,
        };
        let rows = AHEAD.into_iter().filter(|ahead| self.is_there(*ahead));
        let rows = rows.map(|ahead| {
            let volatility = volatility(self.second() + ahead * MINUTE);
            self.row(asked, (self.at(ahead, A_QUARTER), volatility), None)
        });
        let last = (When::Settled, Volatility::AS_IT_GOES);
        let last = std::iter::once_with(|| self.row(asked, last, None));
        rows.chain(last).collect()
    }

    fn by_volatility(&self, asked: &Asked, later: u64) -> Result<Vec<Row>, Untold> {
        if !self.is_there(later) {
            return Err(Untold::TooLate);
        }
        let when = self.at(later, A_QUARTER);
        let row = |times: f64| {
            let volatility = Volatility::ByTheRule { times };
            self.row(asked, (when, volatility), Some(times))
        };
        TIMES.into_iter().map(row).collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/grid.rs"]
mod tests;

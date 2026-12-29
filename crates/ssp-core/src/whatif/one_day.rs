use crate::whatif::behind::{Behind, Form};
use crate::whatif::days::{Day, TradingDays};
use crate::whatif::judge::{self, Timed};
use crate::whatif::known::{Before, Known, NotKnown};
use crate::whatif::looking::{Asks, DaysBefore, Folders, days_before};
use crate::whatif::past_table::PastTable;
use crate::whatif::played::PlayedDay;
use crate::whatif::smiles::Smiles;
use crate::whatif::walk::Walk;
use std::path::Path;

const NO_EXPIRY: &str = "its options name no expiry";
const NO_DAYS: &str = "the trading days to its expiry are not known";

#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub known: judge::Known<'a>,
    pub table: &'a PastTable,
    pub recent: &'a Path,
    pub asks: Asks<'a>,
}

pub struct OneDay<'a, D> {
    day: &'a D,
    of: Day,
    around: Around<'a>,
    trading: TradingDays,
    timed: Timed,
    before: DaysBefore,
}

impl<'a, D: PlayedDay> OneDay<'a, D> {
    pub fn of(day: &'a D, around: Around<'a>) -> Result<Self, String> {
        Self::with(day, around, |trading| {
            days_before(
                Folders::of_candles(around.recent, around.asks),
                (around.known.index, day.date()),
                trading,
                around.known.sessions,
            )
        })
    }

    pub fn with(
        day: &'a D,
        around: Around<'a>,
        before: impl FnOnce(&TradingDays) -> Result<DaysBefore, String>,
    ) -> Result<Self, String> {
        let date = day.date();
        let expiry = day.expiry().ok_or(NO_EXPIRY)?;
        let trading = around.known.trading.going_on(expiry);
        let days = trading.through(date, expiry).ok_or(NO_DAYS)?;
        let of = Day {
            date,
            expiry,
            days_left: days.len() - 1,
        };
        let known = judge::Known {
            trading: &trading,
            ..around.known
        };
        let timed = Timed::of(of, &known).map_err(|reason| reason.name().to_string())?;
        let before = before(&trading)?;
        Ok(Self {
            day,
            of,
            around,
            trading,
            timed,
            before,
        })
    }

    pub fn behind(&self, form: Form) -> Result<Behind, NotKnown> {
        let of = (self.of, &self.timed);
        Behind::of(
            of,
            self.around.table,
            &self.around(),
            &self.before.week,
            form,
        )
    }

    pub fn around(&self) -> judge::Known<'_> {
        judge::Known {
            trading: &self.trading,
            ..self.around.known
        }
    }

    pub fn known(&self, second: u64) -> Result<Known, NotKnown> {
        let stands = Before {
            day: self.of,
            timed: &self.timed,
            evening: self.before.evening,
        };
        let known = Known::at(self.day, second, stands)?;
        match self.around.asks {
            Asks::ToLook | Asks::ToStart(_) | Asks::ToStartLater(_) => known.held_well_enough(),
            Asks::ToJudge | Asks::Opened(_) => Ok(known),
        }
    }

    pub fn day(&self) -> &'a D {
        self.day
    }

    pub fn table(&self) -> &'a PastTable {
        self.around.table
    }

    pub fn timed(&self) -> &Timed {
        &self.timed
    }

    pub fn smiles(&self) -> Smiles {
        Smiles::of(self.day, &self.timed)
    }

    pub fn week(&self) -> &[Walk] {
        &self.before.week
    }

    pub fn yesterday(&self) -> Option<&Walk> {
        self.before.week.last()
    }
}

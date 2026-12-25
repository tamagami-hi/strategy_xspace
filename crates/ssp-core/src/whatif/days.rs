use crate::calendar::market::is_trading_day;
use crate::candles::calendar::Calendar;
use crate::exchange::Exchange;
use crate::tables::HolidayRow;
use std::collections::BTreeMap;
use time::Date;
use time::macros::date;

const LOCKED_YEAR: i32 = 2024;
const LOCKED_FROM: Date = date!(2026 - 09 - 01);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Index {
    Nifty,
    Sensex,
}

impl Index {
    pub const ALL: [Self; 2] = [Self::Nifty, Self::Sensex];

    pub fn name(self) -> &'static str {
        match self {
            Self::Nifty => "NIFTY",
            Self::Sensex => "SENSEX",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|index| index.name() == name)
    }

    pub fn exchange(self) -> Exchange {
        match self {
            Self::Nifty => Exchange::Nse,
            Self::Sensex => Exchange::Bse,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    Year2024,
    SinceSeptember2026,
    Sensex,
}

impl Lock {
    pub fn on(index: Index, date: Date) -> Option<Self> {
        match index {
            Index::Sensex => Some(Self::Sensex),
            Index::Nifty if date.year() == LOCKED_YEAR => Some(Self::Year2024),
            Index::Nifty => (date >= LOCKED_FROM).then_some(Self::SinceSeptember2026),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradingDays {
    dates: Vec<Date>,
}

impl TradingDays {
    pub fn held(calendar: &Calendar, exchange: Exchange, holidays: &[HolidayRow]) -> Self {
        let dates = calendar
            .days
            .iter()
            .map(|day| day.date)
            .filter(|date| is_trading_day(holidays, exchange, *date))
            .collect();
        Self { dates }
    }

    pub fn dates(&self) -> &[Date] {
        &self.dates
    }

    pub fn holds(&self, date: Date) -> bool {
        self.dates.binary_search(&date).is_ok()
    }

    pub fn before(&self, date: Date) -> Option<Date> {
        let at = self.dates.partition_point(|held| *held < date);
        self.dates[..at].last().copied()
    }

    pub fn after(&self, date: Date) -> Option<Date> {
        let at = self.dates.partition_point(|held| *held <= date);
        self.dates.get(at).copied()
    }

    pub fn through(&self, date: Date, expiry: Date) -> Option<&[Date]> {
        let from = self.dates.binary_search(&date).ok()?;
        let to = self.dates.binary_search(&expiry).ok()?;
        self.dates.get(from..=to)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day {
    pub date: Date,
    pub expiry: Date,
    pub days_left: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftOut {
    NoTradingDay,
    NoExpiry,
    ExpiryNotHeld,
}

impl LeftOut {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoTradingDay => "no_trading_day",
            Self::NoExpiry => "no_expiry",
            Self::ExpiryNotHeld => "expiry_not_held",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing<D> {
    pub days: Vec<D>,
    pub left_out: Vec<(Date, LeftOut)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeDay(Day);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeSpot(Date);

impl FreeDay {
    pub fn day(&self) -> &Day {
        &self.0
    }
}

impl FreeSpot {
    pub fn date(self) -> Date {
        self.0
    }
}

pub fn free_days(
    index: Index,
    calendar: &Calendar,
    trading: &TradingDays,
    expiries: impl FnOnce(&[Date]) -> BTreeMap<Date, Date>,
) -> Listing<FreeDay> {
    let listed = listed(
        calendar,
        trading,
        |date| Lock::on(index, date).is_none(),
        expiries,
    );
    Listing {
        days: listed.days.into_iter().map(FreeDay).collect(),
        left_out: listed.left_out,
    }
}

pub fn free_spots(index: Index, calendar: &Calendar, trading: &TradingDays) -> Vec<FreeSpot> {
    calendar
        .days
        .iter()
        .filter(|day| day.spot && trading.holds(day.date) && Lock::on(index, day.date).is_none())
        .map(|day| FreeSpot(day.date))
        .collect()
}

pub(super) fn listed(
    calendar: &Calendar,
    trading: &TradingDays,
    wanted: impl Fn(Date) -> bool,
    expiries: impl FnOnce(&[Date]) -> BTreeMap<Date, Date>,
) -> Listing<Day> {
    let held: Vec<Date> = calendar
        .days
        .iter()
        .filter(|day| day.chain && wanted(day.date))
        .map(|day| day.date)
        .collect();
    let (dates, evenings): (Vec<Date>, Vec<Date>) =
        held.into_iter().partition(|date| trading.holds(*date));
    let expiries = expiries(&dates);
    let mut listing = Listing {
        days: Vec::new(),
        left_out: evenings
            .into_iter()
            .map(|date| (date, LeftOut::NoTradingDay))
            .collect(),
    };
    for date in dates {
        match expiries.get(&date) {
            None => listing.left_out.push((date, LeftOut::NoExpiry)),
            Some(expiry) => match trading.through(date, *expiry) {
                None => listing.left_out.push((date, LeftOut::ExpiryNotHeld)),
                Some(days) => listing.days.push(Day {
                    date,
                    expiry: *expiry,
                    days_left: days.len() - 1,
                }),
            },
        }
    }
    listing.left_out.sort();
    listing
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/days.rs"]
pub(crate) mod tests;

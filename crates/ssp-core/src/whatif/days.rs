use crate::calendar::market::{holidays_listed, is_trading_day};
use crate::candles::calendar::{Calendar, chain_dates};
use crate::exchange::Exchange;
use crate::tables::HolidayRow;
use std::collections::BTreeMap;
use time::Date;
use time::macros::date;

const LOCKED_YEAR: i32 = 2024;
const LOCKED_FROM: Date = date!(2026 - 09 - 01);
pub(super) const FOLLOWED_FROM: Date = date!(2026 - 12 - 28);
const LOCKED_TO: Date = date!(2026 - 12 - 24);
pub(super) const READ_FOR_STUDY: [Date; 6] = [
    date!(2026 - 10 - 27),
    date!(2026 - 12 - 18),
    date!(2026 - 12 - 21),
    date!(2026 - 12 - 22),
    date!(2026 - 12 - 23),
    date!(2026 - 12 - 24),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Index {
    Nifty,
    Banknifty,
    Finnifty,
    Sensex,
}

impl Index {
    pub const ALL: [Self; 4] = [Self::Nifty, Self::Banknifty, Self::Finnifty, Self::Sensex];

    pub fn name(self) -> &'static str {
        match self {
            Self::Nifty => "NIFTY",
            Self::Banknifty => "BANKNIFTY",
            Self::Finnifty => "FINNIFTY",
            Self::Sensex => "SENSEX",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|index| index.name() == name)
    }

    pub fn exchange(self) -> Exchange {
        match self {
            Self::Nifty | Self::Banknifty | Self::Finnifty => Exchange::Nse,
            Self::Sensex => Exchange::Bse,
        }
    }

    pub fn clock_index(self) -> Self {
        match self {
            Self::Banknifty => Self::Banknifty,
            Self::Finnifty => Self::Finnifty,
            Self::Nifty | Self::Sensex => Self::Nifty,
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
            _ if date.year() == LOCKED_YEAR => Some(Self::Year2024),
            _ => (LOCKED_FROM..=LOCKED_TO)
                .contains(&date)
                .then_some(Self::SinceSeptember2026),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradingDays {
    exchange: Exchange,
    holidays: Vec<HolidayRow>,
    dates: Vec<Date>,
    not_held: Vec<Date>,
}

impl TradingDays {
    pub fn held(calendar: &Calendar, exchange: Exchange, holidays: &[HolidayRow]) -> Self {
        let trades = |date: &Date| is_trading_day(holidays, exchange, *date);
        let listed = calendar.days.iter().map(|day| day.date);
        let dates: Vec<Date> = listed.filter(trades).collect();
        let first = dates.first().copied();
        let every = std::iter::successors(first, |date| date.next_day());
        let not_held = every
            .take_while(|date| dates.last().is_some_and(|last| date < last))
            .filter(|date| trades(date) && dates.binary_search(date).is_err())
            .collect();
        Self {
            exchange,
            holidays: holidays.to_vec(),
            dates,
            not_held,
        }
    }

    pub fn going_on(&self, to: Date) -> Self {
        let last = self.dates.last().copied();
        let later = std::iter::successors(last, |date| date.next_day()).skip(1);
        let listed = |date: &Date| holidays_listed(&self.holidays, self.exchange, date.year());
        let later = later.take_while(|date| *date <= to && listed(date));
        let mut whole = self.clone();
        let trades = |date: &Date| is_trading_day(&self.holidays, self.exchange, *date);
        whole.dates.extend(later.filter(trades));
        whole
    }

    pub fn dates(&self) -> &[Date] {
        &self.dates
    }

    pub fn holds(&self, date: Date) -> bool {
        self.dates.binary_search(&date).is_ok()
    }

    pub fn missing(&self, files: &[Date]) -> Vec<Date> {
        let (Some(first), Some(last)) = (files.first(), files.last()) else {
            return Vec::new();
        };
        let trading = self.dates.iter().chain(&self.not_held).copied();
        let mut missing: Vec<Date> = trading
            .filter(|date| (first..=last).contains(&date) && files.binary_search(date).is_err())
            .collect();
        missing.sort();
        missing
    }

    pub fn before(&self, date: Date) -> Option<Date> {
        let at = self.dates.partition_point(|held| *held < date);
        let before = self.dates[..at].last().copied()?;
        self.is_whole(before, date).then_some(before)
    }

    pub fn after(&self, date: Date) -> Option<Date> {
        let at = self.dates.partition_point(|held| *held <= date);
        let after = self.dates.get(at).copied()?;
        self.is_whole(date, after).then_some(after)
    }

    pub fn through(&self, date: Date, expiry: Date) -> Option<&[Date]> {
        let from = self.dates.binary_search(&date).ok()?;
        let to = self.dates.binary_search(&expiry).ok()?;
        let days = self.dates.get(from..=to)?;
        self.is_whole(date, expiry).then_some(days)
    }

    fn is_whole(&self, from: Date, to: Date) -> bool {
        let at = self.not_held.partition_point(|date| *date <= from);
        self.not_held.get(at).is_none_or(|date| *date >= to)
    }

    pub(super) fn unlisted(&self, date: Date) -> LeftOut {
        match is_trading_day(&self.holidays, self.exchange, date) {
            true => LeftOut::DayNotHeld,
            false => LeftOut::NoTradingDay,
        }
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
    DayNotHeld,
    NoExpiry,
    ExpiryNotHeld,
    PathNotHeld,
    ReadForStudy,
    NeverJudged,
}

impl LeftOut {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoTradingDay => "no_trading_day",
            Self::DayNotHeld => "day_not_held",
            Self::NoExpiry => "no_expiry",
            Self::ExpiryNotHeld => "expiry_not_held",
            Self::PathNotHeld => "path_not_held",
            Self::ReadForStudy => "read_for_study",
            Self::NeverJudged => "never_judged",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing<D> {
    pub days: Vec<D>,
    pub left_out: Vec<(Date, LeftOut)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeDay {
    index: Index,
    day: Day,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeSpot {
    index: Index,
    date: Date,
}

impl FreeDay {
    pub fn index(&self) -> Index {
        self.index
    }

    pub fn day(&self) -> &Day {
        &self.day
    }
}

impl FreeSpot {
    pub fn index(self) -> Index {
        self.index
    }

    pub fn date(self) -> Date {
        self.date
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
        days: listed
            .days
            .into_iter()
            .map(|day| FreeDay { index, day })
            .collect(),
        left_out: listed.left_out,
    }
}

pub fn judged_days(free: Listing<FreeDay>) -> Listing<FreeDay> {
    let (days, later): (Vec<FreeDay>, Vec<FreeDay>) =
        (free.days.into_iter()).partition(|free| free.day.date <= LOCKED_TO);
    let mut left_out = free.left_out;
    left_out.extend(
        later
            .iter()
            .map(|free| (free.day.date, LeftOut::NeverJudged)),
    );
    left_out.sort();
    Listing { days, left_out }
}

pub fn free_spots(index: Index, calendar: &Calendar, trading: &TradingDays) -> Vec<FreeSpot> {
    calendar
        .days
        .iter()
        .filter(|day| day.spot && trading.holds(day.date) && Lock::on(index, day.date).is_none())
        .map(|day| FreeSpot {
            index,
            date: day.date,
        })
        .collect()
}

pub(super) fn listed(
    calendar: &Calendar,
    trading: &TradingDays,
    wanted: impl Fn(Date) -> bool,
    expiries: impl FnOnce(&[Date]) -> BTreeMap<Date, Date>,
) -> Listing<Day> {
    let chains = chain_dates(&calendar.days);
    let missing = trading.missing(&chains).into_iter();
    let missing = missing.map(|date| (date, LeftOut::DayNotHeld));
    let held = chains.into_iter().filter(|date| wanted(*date));
    let (dates, others): (Vec<Date>, Vec<Date>) = held.partition(|date| trading.holds(*date));
    let expiries = expiries(&dates);
    let others = others.into_iter();
    let mut listing = Listing {
        days: Vec::new(),
        left_out: others
            .map(|date| (date, trading.unlisted(date)))
            .chain(missing.filter(|(date, _)| wanted(*date)))
            .collect(),
    };
    for date in dates {
        match on_the_way(trading, date, expiries.get(&date)) {
            Ok(day) => listing.days.push(day),
            Err(reason) => listing.left_out.push((date, reason)),
        }
    }
    listing.left_out.sort();
    listing
}

fn on_the_way(trading: &TradingDays, date: Date, expiry: Option<&Date>) -> Result<Day, LeftOut> {
    let expiry = *expiry.ok_or(LeftOut::NoExpiry)?;
    let days = trading.through(date, expiry);
    let days = days.ok_or_else(|| match trading.holds(expiry) {
        true => LeftOut::PathNotHeld,
        false => LeftOut::ExpiryNotHeld,
    })?;
    Ok(Day {
        date,
        expiry,
        days_left: days.len() - 1,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/days.rs"]
pub(crate) mod tests;

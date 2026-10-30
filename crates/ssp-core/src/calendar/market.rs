use crate::archive::chain::header::IST;
use time::{Date, OffsetDateTime, Time, Weekday};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Exchange {
    Nse,
    Bse,
}

impl Exchange {
    pub const ALL: [Self; 2] = [Self::Nse, Self::Bse];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Segment {
    Fo,
    Cm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionRow {
    pub exchange: Exchange,
    pub segment: Segment,
    pub open: Time,
    pub close: Time,
    pub expiring_index_close: Option<Time>,
    pub effective_from: Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HolidayRow {
    pub date: Date,
    pub exchange: Exchange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketState {
    Closed,
    Open { closes: Time },
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketHours {
    pub date: Date,
    pub trading_day: bool,
    pub state: MarketState,
}

impl MarketHours {
    pub fn holds_work(&self) -> bool {
        self.state != MarketState::Closed
    }
}

pub fn session_in_force(
    rows: &[SessionRow],
    exchange: Exchange,
    segment: Segment,
    date: Date,
) -> Option<&SessionRow> {
    rows.iter()
        .filter(|row| row.exchange == exchange && row.segment == segment)
        .filter(|row| row.effective_from <= date)
        .max_by_key(|row| row.effective_from)
}

pub fn is_trading_day(holidays: &[HolidayRow], exchange: Exchange, date: Date) -> bool {
    let weekend = matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday);
    !weekend
        && !holidays
            .iter()
            .any(|holiday| holiday.date == date && holiday.exchange == exchange)
}

pub fn market_at(
    instant: OffsetDateTime,
    sessions: &[SessionRow],
    holidays: &[HolidayRow],
) -> MarketHours {
    let local = instant.to_offset(IST);
    let (date, now) = (local.date(), local.time());
    let mut trading_day = false;
    let mut unknown = false;
    let mut closes: Option<Time> = None;
    for exchange in Exchange::ALL {
        if !is_trading_day(holidays, exchange, date) {
            continue;
        }
        trading_day = true;
        match session_in_force(sessions, exchange, Segment::Fo, date) {
            None => unknown = true,
            Some(row) if row.open <= now && now < row.close => {
                closes = closes.max(Some(row.close));
            }
            Some(_) => {}
        }
    }
    let state = match closes {
        _ if unknown => MarketState::Unknown,
        Some(closes) => MarketState::Open { closes },
        None => MarketState::Closed,
    };
    MarketHours {
        date,
        trading_day,
        state,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/calendar/market.rs"]
mod tests;

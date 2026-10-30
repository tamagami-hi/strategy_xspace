use crate::archive::chain::header::IST;
use crate::exchange::Exchange;
use crate::tables::{HolidayRow, Segment, SessionRow, holiday_on, session_in_force};
use time::{Date, OffsetDateTime, Time, Weekday};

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

pub fn is_trading_day(holidays: &[HolidayRow], exchange: Exchange, date: Date) -> bool {
    let weekend = matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday);
    !weekend && holiday_on(holidays, exchange, date).is_none()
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

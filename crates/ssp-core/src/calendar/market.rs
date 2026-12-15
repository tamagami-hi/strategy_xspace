use crate::archive::chain::header::IST;
use crate::exchange::Exchange;
use crate::tables::{DayKind, HolidayRow, Segment, SessionRow, holiday_on, session_in_force};
use time::{Date, Duration, OffsetDateTime, Time, Weekday};

const DAYS_BEFORE: i64 = 365;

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
    let weekday_session = !weekend && holiday_on(holidays, exchange, date).is_none();
    weekday_session || full_session_on(holidays, exchange, date)
}

pub fn full_session_on(holidays: &[HolidayRow], exchange: Exchange, date: Date) -> bool {
    holidays
        .iter()
        .any(|row| row.date == date && row.exchange == exchange && row.kind == DayKind::FullSession)
}

pub fn holidays_listed(holidays: &[HolidayRow], exchange: Exchange, year: i32) -> bool {
    holidays.iter().any(|row| {
        row.kind == DayKind::Holiday && row.exchange == exchange && row.date.year() == year
    })
}

pub fn holds_a_session(
    sessions: &[SessionRow],
    holidays: &[HolidayRow],
    exchange: Exchange,
    date: Date,
) -> bool {
    let special = sessions.iter().any(|row| {
        row.exchange == exchange && row.segment == Segment::Fo && row.on_date == Some(date)
    });
    special || is_trading_day(holidays, exchange, date)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unannualised {
    Unclassified,
    NoSessions,
    HolidaysMissing {
        exchange: Exchange,
        first_year: i32,
        last_year: i32,
    },
}

fn unlisted_years(date: Date, exchange: Exchange, holidays: &[HolidayRow]) -> Option<(i32, i32)> {
    let first = date.checked_sub(Duration::days(DAYS_BEFORE))?.year();
    let last = date.previous_day()?.year();
    let mut unlisted = (first..=last).filter(|year| !holidays_listed(holidays, exchange, *year));
    let earliest = unlisted.next()?;
    Some((earliest, unlisted.next_back().unwrap_or(earliest)))
}

pub fn sessions_before(
    date: Date,
    exchange: Exchange,
    holidays: &[HolidayRow],
) -> Result<f64, Unannualised> {
    if let Some((first_year, last_year)) = unlisted_years(date, exchange, holidays) {
        return Err(Unannualised::HolidaysMissing {
            exchange,
            first_year,
            last_year,
        });
    }
    let year = (1..=DAYS_BEFORE).filter_map(|back| date.checked_sub(Duration::days(back)));
    let sessions = year
        .filter(|day| is_trading_day(holidays, exchange, *day))
        .count();
    if sessions == 0 {
        return Err(Unannualised::NoSessions);
    }
    Ok(sessions as f64)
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
        if !holds_a_session(sessions, holidays, exchange, date) {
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/calendar/market_special.rs"]
mod special_tests;

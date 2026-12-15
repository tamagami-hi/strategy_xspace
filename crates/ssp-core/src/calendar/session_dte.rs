use crate::calendar::market::{full_session_on, holidays_listed, is_trading_day};
use crate::exchange::Exchange;
use crate::tables::HolidayRow;
use serde_json::{Value, json};
use time::Date;

pub const SESSION_DTE_UNKNOWN: &str = "session_dte_unknown";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolidaysMissing {
    pub exchange: Exchange,
    pub years: Vec<i32>,
}

impl HolidaysMissing {
    pub fn cause(&self) -> Value {
        json!({
            "cause": "no_holiday_rows",
            "exchange": self.exchange.name(),
            "years": self.years,
        })
    }
}

pub fn session_dte(
    expiry: Date,
    date: Date,
    exchange: Exchange,
    holidays: &[HolidayRow],
) -> Result<i64, HolidaysMissing> {
    let first = date.next_day().map_or(i32::MAX, Date::year);
    let years: Vec<i32> = (first..=expiry.year())
        .filter(|year| !holidays_listed(holidays, exchange, *year))
        .collect();
    if !years.is_empty() && date < expiry {
        return Err(HolidaysMissing { exchange, years });
    }
    let sessions = std::iter::successors(date.next_day(), |day| day.next_day())
        .take_while(|day| *day <= expiry)
        .filter(|day| holds_a_full_session(holidays, exchange, *day))
        .count();
    Ok(sessions as i64)
}

pub fn holds_a_full_session(holidays: &[HolidayRow], exchange: Exchange, date: Date) -> bool {
    is_trading_day(holidays, exchange, date) || full_session_on(holidays, exchange, date)
}

pub fn session_day(
    expiry: Date,
    sessions: i16,
    exchange: Exchange,
    holidays: &[HolidayRow],
) -> Option<Date> {
    let mut day = expiry;
    let mut left = sessions;
    while left > 0 {
        day = day.previous_day()?;
        if day.year() < expiry.year() && session_dte(expiry, day, exchange, holidays).is_err() {
            return None;
        }
        if holds_a_full_session(holidays, exchange, day) {
            left -= 1;
        }
    }
    let counted = session_dte(expiry, day, exchange, holidays).ok()?;
    (counted == i64::from(sessions)).then_some(day)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/calendar/session_dte.rs"]
mod tests;

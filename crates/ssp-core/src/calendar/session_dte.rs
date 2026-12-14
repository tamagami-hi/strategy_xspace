use crate::exchange::Exchange;
use crate::margin::sessions::sessions_to;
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
    let listed = |year: i32| {
        holidays
            .iter()
            .any(|row| row.exchange == exchange && row.date.year() == year)
    };
    let first = date.next_day().map_or(i32::MAX, Date::year);
    let years: Vec<i32> = (first..=expiry.year())
        .filter(|year| !listed(*year))
        .collect();
    if !years.is_empty() && date < expiry {
        return Err(HolidaysMissing { exchange, years });
    }
    Ok(sessions_to(expiry, date, exchange, holidays) as i64)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/calendar/session_dte.rs"]
mod tests;

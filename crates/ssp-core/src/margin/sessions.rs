use crate::calendar::market::is_trading_day;
use crate::exchange::Exchange;
use crate::tables::HolidayRow;
use time::Date;

pub fn previous_session(
    date: Date,
    exchange: Exchange,
    holidays: &[HolidayRow],
    holds: impl Fn(Date) -> bool,
) -> Option<Date> {
    let mut earlier = date.previous_day()?;
    while !holds(earlier) {
        if is_trading_day(holidays, exchange, earlier) {
            return None;
        }
        earlier = earlier.previous_day()?;
    }
    Some(earlier)
}

pub fn sessions_to(expiry: Date, date: Date, exchange: Exchange, holidays: &[HolidayRow]) -> usize {
    std::iter::successors(date.next_day(), |day| day.next_day())
        .take_while(|day| *day <= expiry)
        .filter(|day| is_trading_day(holidays, exchange, *day))
        .count()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/sessions.rs"]
mod tests;

use crate::whatif::days::{Index, TradingDays};
use crate::whatif::past_table::PastTable;
use serde_json::{Value, json};
use time::macros::date;
use time::{Date, Duration, Weekday};

const TUESDAYS_FROM: Date = date!(2025 - 09 - 01);
const A_WEEK: Duration = Duration::days(7);

fn expires_on(index: Index, expiry: Date) -> Option<Weekday> {
    match index {
        Index::Nifty if expiry < TUESDAYS_FROM => Some(Weekday::Thursday),
        Index::Nifty => Some(Weekday::Tuesday),
        Index::Banknifty | Index::Finnifty | Index::Sensex => None,
    }
}

pub fn is_monthly(index: Index, expiry: Date) -> Option<bool> {
    let weekday = expires_on(index, expiry)?;
    let mut days = std::iter::successors(Some(expiry), |date| date.next_day());
    let planned = days.find(|date| date.weekday() == weekday)?;
    Some((planned + A_WEEK).month() != planned.month())
}

pub fn held_against_the_next_expiry(
    table: &PastTable,
    (index, trading): (Index, &TradingDays),
) -> Value {
    let days: Vec<_> = table.days_before(Date::MAX).collect();
    let (mut expiries, mut monthly, mut differ) = (0, 0, Vec::new());
    for two in days.windows(2) {
        let (day, next) = (two[0], two[1]);
        let follows = trading.after(day.date()) == Some(next.date());
        if day.days_left() != 0 || !follows {
            continue;
        }
        let Some(by_rule) = is_monthly(index, day.expiry()) else {
            continue;
        };
        expiries += 1;
        monthly += usize::from(by_rule);
        if by_rule != (next.expiry().month() != day.expiry().month()) {
            differ.push(day.date().to_string());
        }
    }
    json!({"expiry_days": expiries, "monthly": monthly, "differ": differ})
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/monthly.rs"]
mod tests;

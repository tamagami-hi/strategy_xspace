use crate::db::settings;
use crate::db::tables::{self, TablesError};
use sqlx::PgPool;
use ssp_core::archive::chain::header::IST;
use ssp_core::calendar::market::{MarketHours, MarketState, holds_a_session, market_at};
use ssp_core::exchange::Exchange;
use ssp_core::tables::{HolidayRow, Segment, SessionRow, session_in_force};
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hold {
    pub switched_on: bool,
    pub hours: MarketHours,
    pub opens: Option<OffsetDateTime>,
    pub closes: Option<OffsetDateTime>,
    pub held_until: Option<OffsetDateTime>,
}

impl Hold {
    pub fn session_open(&self) -> bool {
        self.hours.holds_work()
    }

    pub fn holds_work(&self) -> bool {
        self.switched_on && self.session_open()
    }

    pub fn starts_after(&self) -> Option<OffsetDateTime> {
        self.held_until.filter(|_| self.holds_work())
    }

    pub fn closed_after_session(&self, now: OffsetDateTime) -> Option<Date> {
        let closes = self.closes?;
        (!self.session_open() && now >= closes).then_some(self.hours.date)
    }
}

pub fn at_ist(date: Date, time: Time) -> OffsetDateTime {
    PrimitiveDateTime::new(date, time).assume_offset(IST)
}

pub fn hold_at(
    now: OffsetDateTime,
    switched_on: bool,
    sessions: &[SessionRow],
    holidays: &[HolidayRow],
) -> Hold {
    let hours = market_at(now, sessions, holidays);
    let rows: Vec<&SessionRow> = Exchange::ALL
        .into_iter()
        .filter(|exchange| holds_a_session(sessions, holidays, *exchange, hours.date))
        .filter_map(|exchange| session_in_force(sessions, exchange, Segment::Fo, hours.date))
        .collect();
    let window = |pick: fn(&SessionRow) -> Time, earliest: bool| {
        let times = rows.iter().map(|row| pick(row));
        let chosen = if earliest { times.min() } else { times.max() };
        chosen.map(|time| at_ist(hours.date, time))
    };
    let held_until = match hours.state {
        MarketState::Open { closes } => Some(at_ist(hours.date, closes)),
        MarketState::Closed | MarketState::Unknown => None,
    };
    Hold {
        switched_on,
        hours,
        opens: window(|row| row.open, true),
        closes: window(|row| row.close, false),
        held_until,
    }
}

pub async fn current(pool: &PgPool, now: OffsetDateTime) -> Result<Hold, TablesError> {
    let sessions = tables::sessions(pool).await?;
    let holidays = tables::holidays(pool).await?;
    let switched_on = settings::market_hours_hold(pool).await?;
    Ok(hold_at(now, switched_on, &sessions, &holidays))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/hold.rs"]
mod tests;

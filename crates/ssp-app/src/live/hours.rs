use crate::jobs::hold::at_ist;
use ssp_core::archive::chain::header::IST;
use ssp_core::calendar::market::holds_a_session;
use ssp_core::exchange::Exchange;
use ssp_core::tables::{HolidayRow, Segment, SessionRow, session_in_force};
use time::macros::time;
use time::{Date, Duration, OffsetDateTime, Time};

const TOKEN_AT: Time = time!(08:32:07);
const LINE_BEFORE_THE_OPEN: Duration = Duration::minutes(5);
const LIST_WAITED_FOR_UNTIL: Duration = Duration::minutes(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hours {
    pub date: Date,
    pub open: OffsetDateTime,
    pub close: OffsetDateTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Today {
    NoSession(Date),
    HoursUnknown(Date),
    Session(Hours),
}

impl Today {
    pub fn date(&self) -> Date {
        match self {
            Self::NoSession(date) | Self::HoursUnknown(date) => *date,
            Self::Session(hours) => hours.date,
        }
    }

    pub fn hours(&self) -> Option<&Hours> {
        match self {
            Self::Session(hours) => Some(hours),
            Self::NoSession(_) | Self::HoursUnknown(_) => None,
        }
    }
}

impl Hours {
    pub fn token_from(&self) -> OffsetDateTime {
        at_ist(self.date, TOKEN_AT)
    }

    pub fn line_from(&self) -> OffsetDateTime {
        self.open - LINE_BEFORE_THE_OPEN
    }

    pub fn list_missed_at(&self) -> OffsetDateTime {
        self.open - LIST_WAITED_FOR_UNTIL
    }

    pub fn hold(&self, now: OffsetDateTime) -> bool {
        (self.open..=self.close).contains(&now)
    }
}

pub fn today(
    now: OffsetDateTime,
    sessions: &[SessionRow],
    holidays: &[HolidayRow],
    exchanges: &[Exchange],
) -> Today {
    let date = now.to_offset(IST).date();
    let mut held: Option<(Time, Time)> = None;
    let mut is_a_day = false;
    for exchange in exchanges {
        if !holds_a_session(sessions, holidays, *exchange, date) {
            continue;
        }
        is_a_day = true;
        let Some(row) = session_in_force(sessions, *exchange, Segment::Fo, date) else {
            return Today::HoursUnknown(date);
        };
        let (open, close) = held.unwrap_or((row.open, row.close));
        held = Some((open.min(row.open), close.max(row.close)));
    }
    match held {
        Some((open, close)) if is_a_day => Today::Session(Hours {
            date,
            open: at_ist(date, open),
            close: at_ist(date, close),
        }),
        _ => Today::NoSession(date),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/hours.rs"]
pub(crate) mod tests;

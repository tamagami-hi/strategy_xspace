use crate::live::hours::{Hours, Today};
use time::{Duration, OffsetDateTime};

const STANDS_STILL_AFTER: Duration = Duration::seconds(30);
const FIRST_PRICE_WITHIN: Duration = Duration::minutes(1);
pub const NOT_SET_UP: &str = "not_set_up";
const NO_FILE: &str = "no_file";
pub const LINE_LOST: &str = "line_lost";
pub const LINE_REFUSED: &str = "line_refused";
pub const LINE_LATE: &str = "line_late";
pub const NO_LIST: &str = "no_list";
const NO_SESSION: &str = "no_session";
const HOURS_UNKNOWN: &str = "hours_unknown";
const FOR_EVERYBODY: [&str; 8] = [
    LINE_LATE,
    NOT_SET_UP,
    NO_FILE,
    LINE_LOST,
    LINE_REFUSED,
    NO_LIST,
    NO_SESSION,
    HOURS_UNKNOWN,
];

pub fn for_everybody(reason: &str) -> &'static str {
    let named = FOR_EVERYBODY.into_iter().find(|name| *name == reason);
    named.unwrap_or(LINE_LOST)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Off,
    NoSession,
    Waiting,
    Live,
    Stopped,
    Closed,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::NoSession => "no_session",
            Self::Waiting => "waiting",
            Self::Live => "live",
            Self::Stopped => "stopped",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    Token,
    List,
    Line,
    Open,
}

impl For {
    pub fn name(self) -> &'static str {
        match self {
            Self::Token => "token",
            Self::List => "list",
            Self::Line => "line",
            Self::Open => "open",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    NotSetUp,
    Waiting {
        what: For,
        expected: Option<OffsetDateTime>,
        reason: Option<&'static str>,
    },
    Delivers {
        last: OffsetDateTime,
    },
    Stopped {
        reason: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum From {
    Line,
    File,
}

impl From {
    pub fn name(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::File => "file",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastPrice {
    pub at: OffsetDateTime,
    pub from: From,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    pub state: State,
    pub waiting_for: Option<For>,
    pub expected: Option<OffsetDateTime>,
    pub reason: Option<&'static str>,
    pub since: Option<OffsetDateTime>,
    pub last_price: Option<LastPrice>,
}

#[derive(Debug, Clone, Copy)]
pub struct Facts {
    pub now: OffsetDateTime,
    pub today: Today,
    pub has_a_source: bool,
    pub line: Line,
    pub file: Option<OffsetDateTime>,
    pub before: Standing,
}

impl Standing {
    pub const UNKNOWN: Self = Self {
        state: State::Waiting,
        waiting_for: None,
        expected: None,
        reason: None,
        since: None,
        last_price: None,
    };

    fn of(state: State) -> Self {
        Self {
            state,
            ..Self::UNKNOWN
        }
    }
}

impl Facts {
    fn why_not_the_line(&self) -> Option<&'static str> {
        match self.line {
            Line::NotSetUp => Some(NOT_SET_UP),
            Line::Waiting { reason, .. } => reason,
            Line::Stopped { reason } => Some(reason),
            Line::Delivers { last } => (self.now - last > STANDS_STILL_AFTER).then_some(LINE_LOST),
        }
    }

    fn newest(&self, hours: &Hours) -> Option<LastPrice> {
        let fresh = |at: &OffsetDateTime| self.now - *at <= STANDS_STILL_AFTER;
        let line = match self.line {
            Line::Delivers { last } => Some(last).filter(fresh).map(|at| LastPrice {
                at,
                from: From::Line,
            }),
            _ => None,
        };
        let file = self.file.filter(fresh).map(|at| LastPrice {
            at,
            from: From::File,
        });
        line.or(file).filter(|price| price.at >= hours.open)
    }

    fn without_a_price(&self, hours: &Hours) -> Standing {
        let last_price = self.before.last_price;
        let is_early = self.now < hours.open + FIRST_PRICE_WITHIN;
        let waits = |what, expected, reason| Standing {
            waiting_for: Some(what),
            expected,
            reason,
            last_price,
            ..Standing::of(State::Waiting)
        };
        match self.line {
            Line::Waiting {
                what,
                expected,
                reason,
            } => waits(what, expected, reason),
            _ if is_early => waits(For::Open, Some(hours.open), self.why_not_the_line()),
            line => Standing {
                reason: match line {
                    Line::NotSetUp => Some(NO_FILE),
                    _ => self.why_not_the_line().or(Some(NO_FILE)),
                },
                last_price,
                ..Standing::of(State::Stopped)
            },
        }
    }

    pub fn standing(&self) -> Standing {
        if !self.has_a_source {
            return Standing {
                reason: Some(NOT_SET_UP),
                ..Standing::of(State::Off)
            };
        }
        let hours = match self.today {
            Today::Session(hours) => hours,
            Today::NoSession(_) | Today::HoursUnknown(_) => {
                return Standing {
                    reason: Some(match self.today {
                        Today::HoursUnknown(_) => HOURS_UNKNOWN,
                        _ => NO_SESSION,
                    }),
                    ..Standing::of(State::NoSession)
                };
            }
        };
        if self.now >= hours.close {
            return Standing {
                last_price: self.before.last_price,
                ..Standing::of(State::Closed)
            };
        }
        let Some(price) = self.newest(&hours) else {
            return self.without_a_price(&hours);
        };
        Standing {
            reason: match price.from {
                From::Line => None,
                From::File => self.why_not_the_line(),
            },
            since: self.before.since.or(Some(self.now)),
            last_price: Some(price),
            ..Standing::of(State::Live)
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/standing.rs"]
mod tests;

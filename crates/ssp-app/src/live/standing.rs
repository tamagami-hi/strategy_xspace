use crate::live::hours::{Hours, Today};
use time::{Duration, OffsetDateTime};

const FILE_STANDS_STILL_AFTER: Duration = Duration::seconds(30);
const FIRST_PRICE_WITHIN: Duration = Duration::minutes(1);
pub const NOT_SET_UP: &str = "not_set_up";
const NO_FILE: &str = "no_file";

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

impl Line {
    fn why(&self) -> Option<&'static str> {
        match self {
            Self::NotSetUp => Some(NOT_SET_UP),
            Self::Waiting { reason, .. } => *reason,
            Self::Delivers { .. } => None,
            Self::Stopped { reason } => Some(reason),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Line,
    File,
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
    fn newest(&self, hours: &Hours) -> Option<LastPrice> {
        let fresh = |at: &OffsetDateTime| self.now - *at <= FILE_STANDS_STILL_AFTER;
        let line = match self.line {
            Line::Delivers { last } => Some(LastPrice {
                at: last,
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
            _ if is_early => waits(For::Open, Some(hours.open), self.line.why()),
            line => Standing {
                reason: match line {
                    Line::Stopped { reason } => Some(reason),
                    _ => Some(NO_FILE),
                },
                last_price,
                ..Standing::of(State::Stopped)
            },
        }
    }

    pub fn standing(&self) -> Standing {
        if !self.has_a_source {
            return Standing::of(State::Off);
        }
        let hours = match self.today {
            Today::Session(hours) => hours,
            Today::NoSession(_) | Today::HoursUnknown(_) => {
                return Standing {
                    reason: Some(match self.today {
                        Today::HoursUnknown(_) => "hours_unknown",
                        _ => "no_session",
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
                From::File => self.line.why(),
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

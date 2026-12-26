use crate::replay::book::Instrument;
use crate::replay::futures::NoFutures;
use ssp_core::archive::chain::header::IST;
use ssp_core::candles::replay_day::NoCandleFutures;
use ssp_core::instrument::KeyError;
use ssp_core::spec::issue::Issue;
use ssp_core::tables::InstrumentKind;
use time::{Date, OffsetDateTime};

const PAISE: i64 = 100;
const ATTACHED: &str =
    "a manual book is kept only on a replay with no strategy, and this replay follows one";
const WHAT_IF: &str = "no order is placed on a replay with a what-if: take the what-if off first";
const NO_CHAIN: &str = "the day has no option chain: a stock's day holds its last price, and a candle day with no chain file its spot";
const NO_FUTURE: &str = "the replay's day holds no future";
const OFF_AXIS: &str = "its strike is not on that second's frame";
const NO_FRAME: &str = "the futures file has no frame at or before it";
const NO_CHAIN_FRAME: &str = "the chain has no frame at or before it";
const KEY_REUSED: &str = "the key was sent before with another order";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoPrice {
    OffAxis,
    NoFrame,
    NoChainFrame,
    NoTrade,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    StrategyAttached,
    WhatIfAttached,
    NoChain,
    NoFuture {
        why: NoFutures,
    },
    OtherExpiry {
        asked: Date,
        held: Date,
    },
    OtherFutures {
        asked: Date,
        held: Vec<Date>,
    },
    NotInDay {
        strike_paise: i64,
    },
    NoPrice {
        instrument: Instrument,
        second: u64,
        why: NoPrice,
    },
    NoLotSize {
        underlying: String,
        kind: InstrumentKind,
        expiry: Date,
        why: Option<String>,
    },
    TooMany {
        lots: i64,
    },
    BookFull,
    AnotherUnderlying {
        book: String,
        replay: String,
    },
    InLeg {
        leg: usize,
        refusal: Box<Refusal>,
    },
    NoAlert {
        alert: u16,
    },
    NoLeg {
        leg: u16,
        second: u64,
    },
    LegExited {
        leg: u16,
        exit_second: u64,
    },
    AlertFired {
        alert: u16,
        second: u64,
    },
    AlertsFull,
    AheadOfReplay {
        asked: u64,
        reached: u64,
    },
    KeyReused,
    AnotherDay {
        book: Date,
        replay: Date,
    },
    OffDay {
        second: u64,
        replay: Date,
    },
    AfterReplay {
        second: u64,
        reached: u64,
    },
    ClosedLater {
        leg: u16,
        exit_second: u64,
        second: u64,
    },
    OtherPrice {
        exit: bool,
        second: u64,
        book_paise: i64,
        day_paise: i64,
    },
    Key(KeyError),
    MadeByRules {
        leg: u16,
        root: u16,
    },
    Rules(Vec<Issue>),
}

pub fn rupees(paise: i64) -> String {
    match paise % PAISE {
        0 => (paise / PAISE).to_string(),
        part => format!("{}.{:02}", paise / PAISE, part.abs()),
    }
}

pub fn day_of(second: u64) -> Option<Date> {
    let at = i64::try_from(second).ok();
    let at = at.and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok());
    at.map(|at| at.to_offset(IST).date())
}

pub fn clock(second: u64) -> String {
    let at = i64::try_from(second).ok();
    let at = at.and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok());
    at.map_or_else(String::new, |at| {
        let time = at.to_offset(IST).time();
        let (hour, minute, second) = (time.hour(), time.minute(), time.second());
        format!("{hour:02}:{minute:02}:{second:02}")
    })
}

fn listed(dates: &[Date]) -> String {
    let named: Vec<String> = dates.iter().map(Date::to_string).collect();
    match named.split_last() {
        None => "on no date".to_string(),
        Some((last, [])) => format!("on {last}"),
        Some((last, rest)) => format!("on {} and {last}", rest.join(", ")),
    }
}

pub fn kind_words(kind: InstrumentKind) -> &'static str {
    match kind {
        InstrumentKind::IndexOption => "index options",
        InstrumentKind::IndexFuture => "index futures",
        InstrumentKind::StockFuture => "stock futures",
        InstrumentKind::StockOption => "stock options",
        InstrumentKind::Equity
        | InstrumentKind::EquityIntraday
        | InstrumentKind::EquityDelivery => "equity",
    }
}

fn no_future(why: &NoFutures) -> String {
    let because = match why {
        NoFutures::NoFile { folder, date } => {
            format!("the archive has no {folder} file for {date}")
        }
        NoFutures::NoRow {
            folder,
            date,
            symbol,
        } => format!("{date}'s {folder} file has no {symbol} row"),
        NoFutures::Unread {
            folder,
            date,
            error,
        } => format!("{date}'s {folder} file could not be read: {error}"),
        NoFutures::Candles(NoCandleFutures::NoFile { file }) => {
            format!("the day has no futures file, {file}")
        }
        NoFutures::Candles(NoCandleFutures::Refused { file, error }) => {
            format!("{file} could not be read: {error}")
        }
    };
    format!("{NO_FUTURE}: {because}")
}

fn named(instrument: &Instrument) -> String {
    let strike = instrument.strike_paise().map(rupees);
    let parts = [Some(instrument.expiry.to_string()), strike];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    format!("the {} {}", parts.join(" "), instrument.kind())
}

impl Refusal {
    pub fn code(&self) -> &'static str {
        match self {
            Self::StrategyAttached => "strategy_attached",
            Self::WhatIfAttached => "what_if_attached",
            Self::NoChain => "no_chain",
            Self::NoFuture { .. } => "no_future",
            Self::OtherExpiry { .. } | Self::OtherFutures { .. } | Self::NotInDay { .. } => {
                "not_in_day"
            }
            Self::NoPrice { .. } => "no_price",
            Self::NoLotSize { .. } => "no_lot_size",
            Self::TooMany { .. } => "too_many_lots",
            Self::BookFull => "book_full",
            Self::AnotherUnderlying { .. } => "another_underlying",
            Self::InLeg { refusal, .. } => refusal.code(),
            Self::NoAlert { .. } => "no_alert",
            Self::NoLeg { .. } => "no_leg",
            Self::LegExited { .. } => "leg_exited",
            Self::AlertFired { .. } => "alert_fired",
            Self::AlertsFull => "alerts_full",
            Self::AheadOfReplay { .. } => "ahead_of_replay",
            Self::KeyReused => "key_reused",
            Self::AnotherDay { .. } | Self::OffDay { .. } => "another_day",
            Self::AfterReplay { .. } => "after_replay",
            Self::ClosedLater { .. } => "closed_later",
            Self::OtherPrice { .. } => "other_price",
            Self::Key(error) => error.code(),
            Self::MadeByRules { .. } => "made_by_rules",
            Self::Rules(_) => "invalid_rules",
        }
    }

    pub fn words(&self) -> String {
        match self {
            Self::StrategyAttached => ATTACHED.to_string(),
            Self::WhatIfAttached => WHAT_IF.to_string(),
            Self::NoChain => NO_CHAIN.to_string(),
            Self::NoFuture { why } => no_future(why),
            Self::OtherExpiry { asked, held } => {
                format!("the day's chain expires on {held}, not on {asked}")
            }
            Self::OtherFutures { asked, held } => {
                format!("the day's futures expire {}, not on {asked}", listed(held))
            }
            Self::NotInDay { strike_paise } => {
                format!("strike {} is not on the day's chain", rupees(*strike_paise))
            }
            Self::NoPrice {
                instrument,
                second,
                why,
            } => {
                let (name, at) = (named(instrument), clock(*second));
                match why {
                    NoPrice::OffAxis => format!("{name} has no price at {at}: {OFF_AXIS}"),
                    NoPrice::NoFrame => format!("{name} has no price at {at}: {NO_FRAME}"),
                    NoPrice::NoChainFrame => {
                        format!("{name} has no price at {at}: {NO_CHAIN_FRAME}")
                    }
                    NoPrice::NoTrade => format!("{name} has no last traded price at {at}"),
                }
            }
            Self::NoLotSize {
                underlying,
                kind,
                expiry,
                why,
            } => {
                let kind = kind_words(*kind);
                let because = why.as_ref().map(|why| format!(": {why}"));
                format!(
                    "no lot size is in force for {underlying} {kind} expiring on {expiry}{}",
                    because.unwrap_or_default()
                )
            }
            Self::TooMany { lots } => format!("{lots} lots are more units than the book counts"),
            Self::BookFull => format!("the book holds {} legs, as many as it can", u16::MAX),
            Self::AnotherUnderlying { book, replay } => {
                format!("the book is {book}'s and the replay is {replay}'s")
            }
            Self::InLeg { leg, refusal } => format!("leg {}: {}", leg + 1, refusal.words()),
            Self::NoAlert { alert } => format!("the book has no alert {alert}"),
            Self::NoLeg { leg, second } => {
                format!("the book holds no leg {leg} at {}", clock(*second))
            }
            Self::LegExited { leg, exit_second } => format!(
                "leg {leg} has an exit at {}, so it cannot be undone",
                clock(*exit_second)
            ),
            Self::AlertFired { alert, second } => format!(
                "alert {alert} fired at {} and stays as it fired",
                clock(*second)
            ),
            Self::AlertsFull => format!("the book has held {} alerts, as many as it can", u16::MAX),
            Self::AheadOfReplay { asked, reached } => format!(
                "the order was placed at {}, after the replay's {}",
                clock(*asked),
                clock(*reached)
            ),
            Self::KeyReused => KEY_REUSED.to_string(),
            Self::AnotherDay { book, replay } => {
                format!("the book is of {book} and the replay of {replay}")
            }
            Self::OffDay { second, replay } => format!(
                "{} {} is not on the replay's day, {replay}",
                day_of(*second).map_or_else(String::new, |day| day.to_string()),
                clock(*second)
            ),
            Self::AfterReplay { second, reached } => format!(
                "{} is after the replay's {}: move the replay there first",
                clock(*second),
                clock(*reached)
            ),
            Self::ClosedLater {
                leg,
                exit_second,
                second,
            } => format!(
                "leg {leg} is closed later, at {}, so it cannot be closed again at {}",
                clock(*exit_second),
                clock(*second)
            ),
            Self::OtherPrice {
                exit,
                second,
                book_paise,
                day_paise,
            } => format!(
                "the {} at {} is ₹{} in the book, and the day's last price then was ₹{}",
                if *exit { "exit" } else { "entry" },
                clock(*second),
                rupees(*book_paise),
                rupees(*day_paise)
            ),
            Self::Key(error) => format!("the order's instrument has no key: {error}"),
            Self::MadeByRules { leg, root } => format!(
                "leg {leg} is a re-entry made by leg {root}'s rules: undo or change leg {root}"
            ),
            Self::Rules(issues) => {
                let each: Vec<String> = issues
                    .iter()
                    .map(|issue| format!("{}: {}", issue.path, issue.message))
                    .collect();
                format!("the leg's rules are refused: {}", each.join("; "))
            }
        }
    }
}

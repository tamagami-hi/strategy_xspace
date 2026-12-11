use crate::replay::book::Instrument;
use ssp_core::archive::chain::header::IST;
use time::{Date, OffsetDateTime};

const PAISE: i64 = 100;
const ATTACHED: &str =
    "a manual book is kept only on a replay with no strategy, and this replay follows one";
const NO_CHAIN: &str = "the day has no option chain: a stock's day holds its last price, and a candle day with no chain file its spot";
const NO_FUTURE: &str = "the replay's day holds no future: an index's day holds its option chain only, and a stock's day its last price";
const OFF_AXIS: &str = "its strike is not on that second's frame";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoPrice {
    OffAxis,
    NoTrade,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    StrategyAttached,
    NoChain,
    NoFuture,
    OtherExpiry {
        asked: Date,
        held: Date,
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
        expiry: Date,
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
}

pub fn rupees(paise: i64) -> String {
    match paise % PAISE {
        0 => (paise / PAISE).to_string(),
        part => format!("{}.{:02}", paise / PAISE, part.abs()),
    }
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
            Self::NoChain => "no_chain",
            Self::NoFuture => "no_future",
            Self::OtherExpiry { .. } | Self::NotInDay { .. } => "not_in_day",
            Self::NoPrice { .. } => "no_price",
            Self::NoLotSize { .. } => "no_lot_size",
            Self::TooMany { .. } => "too_many_lots",
            Self::BookFull => "book_full",
            Self::AnotherUnderlying { .. } => "another_underlying",
            Self::InLeg { refusal, .. } => refusal.code(),
        }
    }

    pub fn words(&self) -> String {
        match self {
            Self::StrategyAttached => ATTACHED.to_string(),
            Self::NoChain => NO_CHAIN.to_string(),
            Self::NoFuture => NO_FUTURE.to_string(),
            Self::OtherExpiry { asked, held } => {
                format!("the day's chain expires on {held}, not on {asked}")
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
                    NoPrice::NoTrade => format!("{name} has no last traded price at {at}"),
                }
            }
            Self::NoLotSize { underlying, expiry } => format!(
                "no lot size is in force for {underlying} index options expiring on {expiry}"
            ),
            Self::TooMany { lots } => format!("{lots} lots are more units than the book counts"),
            Self::BookFull => format!("the book holds {} legs, as many as it can", u16::MAX),
            Self::AnotherUnderlying { book, replay } => {
                format!("the book is {book}'s and the replay is {replay}'s")
            }
            Self::InLeg { leg, refusal } => format!("leg {}: {}", leg + 1, refusal.words()),
        }
    }
}

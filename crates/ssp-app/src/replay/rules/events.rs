use crate::replay::book::ExitReason;
use ssp_core::results::fills::Side;
use ssp_core::spec::document::ReentryKind;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hits {
    pub stop: Option<u64>,
    pub target: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Readings {
    pub acted: Hits,
    pub close: Hits,
    pub candles: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub second: u64,
    pub leg: Option<u16>,
    pub stop: Option<i128>,
    pub spot_stop: Option<i128>,
    pub target: Option<i128>,
    pub spot_target: Option<i128>,
    pub waiting: Option<ReentryKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleEvent {
    Exit {
        second: u64,
        leg: u16,
        reason: ExitReason,
        price_paise: i64,
    },
    Awaits {
        second: u64,
        leg: u16,
        reason: ExitReason,
        spot_paise: Option<i64>,
    },
    Reentry {
        second: u64,
        leg: u16,
        price_paise: i64,
        side: Side,
    },
    Refused {
        second: u64,
        code: &'static str,
        words: String,
    },
}

impl RuleEvent {
    pub fn second(&self) -> u64 {
        match self {
            Self::Exit { second, .. }
            | Self::Awaits { second, .. }
            | Self::Reentry { second, .. }
            | Self::Refused { second, .. } => *second,
        }
    }
}

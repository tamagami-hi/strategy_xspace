use super::quote::Quote;
use crate::results::fills::Side;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Model {
    Touch { delay_seconds: u64 },
    Ltp,
}

impl Model {
    pub const NEXT_TOUCH: Self = Self::Touch { delay_seconds: 1 };
    pub const SAME_TOUCH: Self = Self::Touch { delay_seconds: 0 };

    pub fn latency(self) -> u64 {
        match self {
            Self::Touch { delay_seconds } => delay_seconds,
            Self::Ltp => 0,
        }
    }

    pub fn falls_back_to_decision_touch(self) -> bool {
        matches!(self, Self::Touch { delay_seconds } if delay_seconds > 0)
    }

    pub fn price(self, quote: &Quote, side: Side) -> Option<(i64, Option<u64>)> {
        match self {
            Self::Touch { .. } => quote
                .touch(side)
                .map(|(price, displayed)| (price, Some(displayed))),
            Self::Ltp => quote.ltp.map(|price| (price, None)),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/fill.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/delay.rs"]
mod delay_tests;

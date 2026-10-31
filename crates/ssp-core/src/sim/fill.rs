use super::quote::Quote;
use crate::results::fills::Side;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Model {
    NextTouch,
    SameTouch,
    Ltp,
}

impl Model {
    pub fn latency(self) -> u64 {
        match self {
            Self::NextTouch => 1,
            Self::SameTouch | Self::Ltp => 0,
        }
    }

    pub fn price(self, quote: &Quote, side: Side) -> Option<(i64, Option<u64>)> {
        match self {
            Self::NextTouch | Self::SameTouch => quote
                .touch(side)
                .map(|(price, displayed)| (price, Some(displayed))),
            Self::Ltp => quote.ltp.map(|price| (price, None)),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/fill.rs"]
mod tests;

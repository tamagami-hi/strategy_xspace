use super::FeedError;
use super::address::{Origin, is_india_vix};
use crate::archive::chain::columns::{Column, WIRE_ORDER};
use crate::instrument::{InstrumentKey, Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Column(Column),
    SpotPrice,
    Vix,
    Depth,
}

impl Field {
    pub fn name(self) -> &'static str {
        match self {
            Self::Column(column) => column.name(),
            Self::SpotPrice => "spot_price",
            Self::Vix => "vix",
            Self::Depth => "depth",
        }
    }

    pub fn parse(text: &str, key: &InstrumentKey, origin: Origin) -> Result<Self, FeedError> {
        let unknown = || FeedError::UnknownField(format!("{key} has no field {text}"));
        let (kind, vix) = (key.kind(), is_india_vix(key));
        match (kind, origin, text) {
            (Kind::Idx, Origin::Chain(_), "spot_price") if !vix => Ok(Self::SpotPrice),
            (Kind::Idx, Origin::Chain(_), "vix") if vix => Ok(Self::Vix),
            (Kind::Idx, Origin::Chain(_), _) => Err(unknown()),
            (Kind::Opt, _, "depth") => Err(unknown()),
            (_, Origin::Matrix(_), "depth") => Ok(Self::Depth),
            _ => WIRE_ORDER
                .into_iter()
                .find(|column| column.name() == text)
                .map(Self::Column)
                .ok_or_else(unknown),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/field.rs"]
mod tests;

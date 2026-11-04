use super::FeedError;
use super::address::Origin;
use crate::archive::chain::columns::{Column, WIRE_ORDER};
use crate::registry::key::Key;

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

    pub fn parse(text: &str, key: &Key, origin: Origin) -> Result<Self, FeedError> {
        let unknown = || FeedError::UnknownField(format!("{} has no field {text}", key.spelling()));
        match (key, origin, text) {
            (Key::IndexSpot(_), Origin::Chain(_), "spot_price") => Ok(Self::SpotPrice),
            (Key::IndiaVix, Origin::Chain(_), "vix") => Ok(Self::Vix),
            (Key::IndexSpot(_) | Key::IndiaVix, Origin::Chain(_), _) => Err(unknown()),
            (Key::IndexOption { .. }, _, "depth") => Err(unknown()),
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

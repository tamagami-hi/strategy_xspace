use crate::archive::chain::columns::Side;
use crate::archive::layout::Underlying;
use crate::exchange::INDIA_VIX;
use crate::instrument::{InstrumentKey, Kind, OptionSide};
use crate::registry::key::{Index, Key};
use crate::registry::table::Registry;

pub fn registry_key(key: &InstrumentKey) -> Option<Key> {
    let (name, venue) = (key.name(), key.venue());
    let index = || {
        Underlying::from_name(name).map(|underlying| Index {
            underlying,
            exchange: venue,
        })
    };
    let side = match key.side() {
        OptionSide::None => None,
        OptionSide::Ce => Some(Side::Call),
        OptionSide::Pe => Some(Side::Put),
    };
    let strike_paise = i64::from(key.strike_paise());
    Some(match key.kind() {
        Kind::Idx if name == INDIA_VIX => Key::IndiaVix,
        Kind::Idx => Key::IndexSpot(index()?),
        Kind::Opt => Key::IndexOption {
            index: index()?,
            expiry: key.expiry()?,
            strike_paise,
            side: side?,
        },
        Kind::Fut => Key::IndexFuture {
            index: index()?,
            expiry: key.expiry()?,
        },
        Kind::Eq => Key::Stock {
            symbol: name.to_string(),
        },
        Kind::Sfut => Key::StockFuture {
            symbol: name.to_string(),
            expiry: key.expiry()?,
            exchange: venue,
        },
        Kind::Sopt => Key::StockOption {
            symbol: name.to_string(),
            expiry: key.expiry()?,
            strike_paise,
            side: side?,
        },
    })
}

pub fn stored_id(registry: &Registry, key: &InstrumentKey) -> Option<u32> {
    registry.id(&registry_key(key)?)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/bridge.rs"]
mod tests;

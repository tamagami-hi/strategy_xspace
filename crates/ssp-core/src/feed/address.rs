use super::FeedError;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::registry::key::Key;
use crate::registry::register::source_of;
use crate::registry::table::Registry;

const INDIA_VIX_CANONICAL: &str = "NIFTY";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    pub key: Key,
    pub security_id: Option<u32>,
}

impl Instrument {
    pub fn resolve(registry: &Registry, address: &str) -> Result<Self, FeedError> {
        let unknown = || FeedError::UnknownSecurity(format!("{address} is not a security"));
        if address.bytes().all(|byte| byte.is_ascii_digit()) {
            let id: u32 = address.parse().map_err(|_| unknown())?;
            let key = registry.key(id).ok_or_else(unknown)?;
            return Ok(Self {
                key: key.clone(),
                security_id: Some(id),
            });
        }
        let key = Key::parse(address).ok_or_else(unknown)?;
        let security_id = registry.id(&key);
        Ok(Self { key, security_id })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Chain(Underlying),
    Matrix(MatrixKind),
}

impl Origin {
    pub fn parse(text: &str) -> Result<Self, FeedError> {
        let bad = || FeedError::BadRequest(format!("{text} is not an origin"));
        match text {
            "index_fno" => Ok(Self::Matrix(MatrixKind::IndexFno)),
            "stocks" => Ok(Self::Matrix(MatrixKind::Stocks)),
            _ => text
                .strip_prefix("chain:")
                .and_then(Underlying::from_name)
                .map(Self::Chain)
                .ok_or_else(bad),
        }
    }

    pub fn name(self) -> String {
        match self {
            Self::Chain(underlying) => format!("chain:{}", underlying.name()),
            Self::Matrix(MatrixKind::IndexFno) => "index_fno".to_string(),
            Self::Matrix(MatrixKind::Stocks) => "stocks".to_string(),
        }
    }

    pub fn qualifier(self) -> String {
        match self {
            Self::Chain(underlying) => source_of(underlying),
            Self::Matrix(kind) => kind.folder().to_string(),
        }
    }

    pub fn of(key: &Key, asked: Option<Self>) -> Result<Self, FeedError> {
        let canonical = match key {
            Key::IndexSpot(index) | Key::IndexOption { index, .. } => Self::Chain(index.underlying),
            Key::IndiaVix => Underlying::from_name(INDIA_VIX_CANONICAL)
                .map(Self::Chain)
                .ok_or_else(|| FeedError::Internal("India VIX has no chain".to_string()))?,
            Key::IndexFuture { .. } => Self::Matrix(MatrixKind::IndexFno),
            Key::Stock { .. } | Key::StockFuture { .. } => Self::Matrix(MatrixKind::Stocks),
            Key::StockOption { .. } => {
                return Err(FeedError::NoData(format!(
                    "{} is a stock option, which only the candle files hold",
                    key.spelling()
                )));
            }
        };
        let Some(asked) = asked else {
            return Ok(canonical);
        };
        let allowed = asked == canonical
            || matches!(
                (key, asked),
                (Key::IndexSpot(_), Self::Matrix(MatrixKind::IndexFno))
                    | (Key::IndiaVix, Self::Chain(_))
            );
        if allowed {
            Ok(asked)
        } else {
            Err(FeedError::BadRequest(format!(
                "{} does not hold {}",
                asked.name(),
                key.spelling()
            )))
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/address.rs"]
mod tests;

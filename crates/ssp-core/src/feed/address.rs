use super::FeedError;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::exchange::INDIA_VIX;
use crate::instrument::{InstrumentKey, Kind};
use crate::registry::register::source_of;

const INDIA_VIX_CANONICAL: &str = "NIFTY";

pub fn parse_address(text: &str) -> Result<InstrumentKey, FeedError> {
    let key = InstrumentKey::parse(text)?;
    key.check_kind()?;
    Ok(key)
}

pub fn is_india_vix(key: &InstrumentKey) -> bool {
    key.kind() == Kind::Idx && key.name() == INDIA_VIX
}

pub fn chain_of(key: &InstrumentKey) -> Result<Underlying, FeedError> {
    let name = if is_india_vix(key) {
        INDIA_VIX_CANONICAL
    } else {
        key.name()
    };
    Underlying::from_name(name)
        .ok_or_else(|| FeedError::UnknownSecurity(format!("{key} is held by no chain")))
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

    pub fn of(key: &InstrumentKey, asked: Option<Self>) -> Result<Self, FeedError> {
        let canonical = match key.kind() {
            Kind::Idx | Kind::Opt => Self::Chain(chain_of(key)?),
            Kind::Fut => Self::Matrix(MatrixKind::IndexFno),
            Kind::Eq | Kind::Sfut => Self::Matrix(MatrixKind::Stocks),
            Kind::Sopt => {
                return Err(FeedError::NoData(format!(
                    "{key} is a stock option, which only the candle files hold"
                )));
            }
        };
        let Some(asked) = asked else {
            return Ok(canonical);
        };
        let spot = key.kind() == Kind::Idx;
        let allowed = asked == canonical
            || match asked {
                Self::Matrix(MatrixKind::IndexFno) => spot && !is_india_vix(key),
                Self::Chain(_) => is_india_vix(key),
                Self::Matrix(MatrixKind::Stocks) => false,
            };
        if allowed {
            Ok(asked)
        } else {
            Err(FeedError::BadRequest(format!(
                "{} does not hold {key}",
                asked.name()
            )))
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/address.rs"]
mod tests;

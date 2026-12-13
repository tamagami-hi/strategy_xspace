use crate::exchange::UnderlyingKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SecurityKind {
    IndexSpot,
    IndiaVix,
    IndexOption,
    IndexFuture,
    Stock,
    StockFuture,
    StockOption,
}

impl SecurityKind {
    pub const ALL: [Self; 7] = [
        Self::IndexSpot,
        Self::IndiaVix,
        Self::IndexOption,
        Self::IndexFuture,
        Self::Stock,
        Self::StockFuture,
        Self::StockOption,
    ];

    pub fn code(self) -> u8 {
        match self {
            Self::IndexSpot => 1,
            Self::IndiaVix => 2,
            Self::IndexOption => 3,
            Self::IndexFuture => 4,
            Self::Stock => 5,
            Self::StockFuture => 6,
            Self::StockOption => 7,
        }
    }

    pub fn stored_code(self) -> u8 {
        match self {
            Self::StockOption => Self::IndexOption.code(),
            other => other.code(),
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::IndexSpot => "index_spot",
            Self::IndiaVix => "india_vix",
            Self::IndexOption => "index_option",
            Self::IndexFuture => "index_future",
            Self::Stock => "stock",
            Self::StockFuture => "stock_future",
            Self::StockOption => "stock_option",
        }
    }

    pub(crate) fn underlying_kind(self) -> UnderlyingKind {
        match self {
            Self::IndexSpot | Self::IndiaVix | Self::IndexOption | Self::IndexFuture => {
                UnderlyingKind::Index
            }
            Self::Stock | Self::StockFuture | Self::StockOption => UnderlyingKind::Stock,
        }
    }

    pub(crate) fn on_derivatives_segment(self) -> bool {
        matches!(
            self,
            Self::IndexOption | Self::IndexFuture | Self::StockFuture | Self::StockOption
        )
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Self::IndexSpot | Self::IndiaVix => "IDX",
            Self::IndexOption | Self::StockOption => "OPT",
            Self::IndexFuture | Self::StockFuture => "FUT",
            Self::Stock => "EQ",
        }
    }
}

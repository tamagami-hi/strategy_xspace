pub const LEGS: usize = 4;
pub const SCALAR_COLUMNS: usize = 11;
pub const DEPTH_LEVELS: usize = 5;
pub const DEPTH_COLUMN_BYTES: [usize; 6] = [8, 8, 4, 8, 8, 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Leg {
    Spot,
    FutCurrent,
    FutMid,
    FutFar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MatrixPrice {
    Ltp,
    OhlcOpen,
    OhlcHigh,
    OhlcLow,
    OhlcClose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MatrixQuantity {
    Oi,
    Volume,
    BuyQuantity,
    SellQuantity,
    OiDayHigh,
    OiDayLow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BookSide {
    Bid,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DepthField {
    Price,
    Quantity,
    Orders,
}

impl Leg {
    pub const ALL: [Self; LEGS] = [Self::Spot, Self::FutCurrent, Self::FutMid, Self::FutFar];

    pub fn wire_index(self) -> usize {
        match self {
            Self::Spot => 0,
            Self::FutCurrent => 1,
            Self::FutMid => 2,
            Self::FutFar => 3,
        }
    }

    pub fn future_slot(self) -> Option<usize> {
        self.wire_index().checked_sub(1)
    }
}

impl MatrixPrice {
    pub const ALL: [Self; 5] = [
        Self::Ltp,
        Self::OhlcOpen,
        Self::OhlcHigh,
        Self::OhlcLow,
        Self::OhlcClose,
    ];

    pub fn wire_index(self) -> usize {
        match self {
            Self::Ltp => 0,
            Self::OhlcOpen => 7,
            Self::OhlcHigh => 8,
            Self::OhlcLow => 9,
            Self::OhlcClose => 10,
        }
    }
}

impl MatrixQuantity {
    pub const ALL: [Self; 6] = [
        Self::Oi,
        Self::Volume,
        Self::BuyQuantity,
        Self::SellQuantity,
        Self::OiDayHigh,
        Self::OiDayLow,
    ];

    pub fn wire_index(self) -> usize {
        match self {
            Self::Oi => 1,
            Self::Volume => 2,
            Self::BuyQuantity => 3,
            Self::SellQuantity => 4,
            Self::OiDayHigh => 5,
            Self::OiDayLow => 6,
        }
    }
}

impl BookSide {
    pub const ALL: [Self; 2] = [Self::Bid, Self::Ask];
}

impl DepthField {
    pub const ALL: [Self; 3] = [Self::Price, Self::Quantity, Self::Orders];

    pub fn wire_index(self, side: BookSide) -> usize {
        let within = match self {
            Self::Price => 0,
            Self::Quantity => 1,
            Self::Orders => 2,
        };
        match side {
            BookSide::Bid => within,
            BookSide::Ask => 3 + within,
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/matrix/columns.rs"]
mod tests;

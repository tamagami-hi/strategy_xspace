pub const COLUMNS_PER_SIDE: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Call,
    Put,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::Call => Self::Put,
            Self::Put => Self::Call,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PriceField {
    Ltp,
    Bid,
    Ask,
    OhlcOpen,
    OhlcHigh,
    OhlcLow,
    OhlcClose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuantityField {
    Oi,
    Volume,
    BuyQuantity,
    SellQuantity,
    BidQty,
    AskQty,
    OiDayHigh,
    OiDayLow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Column {
    Price(PriceField),
    Quantity(QuantityField),
}

pub const WIRE_ORDER: [Column; COLUMNS_PER_SIDE] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Oi),
    Column::Quantity(QuantityField::Volume),
    Column::Quantity(QuantityField::BuyQuantity),
    Column::Quantity(QuantityField::SellQuantity),
    Column::Price(PriceField::Bid),
    Column::Quantity(QuantityField::BidQty),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::AskQty),
    Column::Quantity(QuantityField::OiDayHigh),
    Column::Quantity(QuantityField::OiDayLow),
    Column::Price(PriceField::OhlcOpen),
    Column::Price(PriceField::OhlcHigh),
    Column::Price(PriceField::OhlcLow),
    Column::Price(PriceField::OhlcClose),
];

impl PriceField {
    pub const ALL: [Self; 7] = [
        Self::Ltp,
        Self::Bid,
        Self::Ask,
        Self::OhlcOpen,
        Self::OhlcHigh,
        Self::OhlcLow,
        Self::OhlcClose,
    ];

    pub fn wire_index(self) -> usize {
        Column::Price(self).wire_index()
    }
}

impl QuantityField {
    pub const ALL: [Self; 8] = [
        Self::Oi,
        Self::Volume,
        Self::BuyQuantity,
        Self::SellQuantity,
        Self::BidQty,
        Self::AskQty,
        Self::OiDayHigh,
        Self::OiDayLow,
    ];

    pub fn wire_index(self) -> usize {
        Column::Quantity(self).wire_index()
    }
}

impl Column {
    pub fn wire_index(self) -> usize {
        match self {
            Self::Price(PriceField::Ltp) => 0,
            Self::Quantity(QuantityField::Oi) => 1,
            Self::Quantity(QuantityField::Volume) => 2,
            Self::Quantity(QuantityField::BuyQuantity) => 3,
            Self::Quantity(QuantityField::SellQuantity) => 4,
            Self::Price(PriceField::Bid) => 5,
            Self::Quantity(QuantityField::BidQty) => 6,
            Self::Price(PriceField::Ask) => 7,
            Self::Quantity(QuantityField::AskQty) => 8,
            Self::Quantity(QuantityField::OiDayHigh) => 9,
            Self::Quantity(QuantityField::OiDayLow) => 10,
            Self::Price(PriceField::OhlcOpen) => 11,
            Self::Price(PriceField::OhlcHigh) => 12,
            Self::Price(PriceField::OhlcLow) => 13,
            Self::Price(PriceField::OhlcClose) => 14,
        }
    }

    pub fn is_price(self) -> bool {
        matches!(self, Self::Price(_))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Price(PriceField::Ltp) => "ltp",
            Self::Price(PriceField::Bid) => "bid",
            Self::Price(PriceField::Ask) => "ask",
            Self::Price(PriceField::OhlcOpen) => "ohlc_open",
            Self::Price(PriceField::OhlcHigh) => "ohlc_high",
            Self::Price(PriceField::OhlcLow) => "ohlc_low",
            Self::Price(PriceField::OhlcClose) => "ohlc_close",
            Self::Quantity(QuantityField::Oi) => "oi",
            Self::Quantity(QuantityField::Volume) => "volume",
            Self::Quantity(QuantityField::BuyQuantity) => "buy_quantity",
            Self::Quantity(QuantityField::SellQuantity) => "sell_quantity",
            Self::Quantity(QuantityField::BidQty) => "bid_qty",
            Self::Quantity(QuantityField::AskQty) => "ask_qty",
            Self::Quantity(QuantityField::OiDayHigh) => "oi_day_high",
            Self::Quantity(QuantityField::OiDayLow) => "oi_day_low",
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/columns.rs"]
mod tests;

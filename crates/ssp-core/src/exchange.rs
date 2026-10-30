#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Exchange {
    Nse,
    Bse,
}

impl Exchange {
    pub const ALL: [Self; 2] = [Self::Nse, Self::Bse];

    pub fn name(self) -> &'static str {
        match self {
            Self::Nse => "NSE",
            Self::Bse => "BSE",
        }
    }

    pub fn derivatives_segment(self) -> &'static str {
        match self {
            Self::Nse => "NFO",
            Self::Bse => "BFO",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|exchange| exchange.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnderlyingKind {
    Index,
    Stock,
}

pub const INDIA_VIX: &str = "INDIAVIX";

const INDEX_ROWS: [(&str, Exchange); 7] = [
    ("BANKEX", Exchange::Bse),
    ("BANKNIFTY", Exchange::Nse),
    ("FINNIFTY", Exchange::Nse),
    (INDIA_VIX, Exchange::Nse),
    ("MIDCPNIFTY", Exchange::Nse),
    ("NIFTY", Exchange::Nse),
    ("SENSEX", Exchange::Bse),
];

const STOCKS: Exchange = Exchange::Nse;

pub fn exchange_of(kind: UnderlyingKind, name: &str) -> Option<Exchange> {
    match kind {
        UnderlyingKind::Index => INDEX_ROWS
            .iter()
            .find(|(index, _)| *index == name)
            .map(|(_, exchange)| *exchange),
        UnderlyingKind::Stock => Some(STOCKS),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/core/exchange.rs"]
mod tests;

use crate::results::trades::OptionType;
use std::collections::BTreeMap;
use time::{Date, PrimitiveDateTime};

pub const SCENARIOS: usize = 16;
const PAISE_OF_A_RUPEE: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Contract {
    Future {
        expiry: Date,
    },
    Option {
        expiry: Date,
        side: OptionType,
        strike: i64,
    },
}

impl Contract {
    pub fn expiry(&self) -> Date {
        match self {
            Self::Future { expiry } | Self::Option { expiry, .. } => *expiry,
        }
    }

    pub fn is_option(&self) -> bool {
        matches!(self, Self::Option { .. })
    }

    pub fn spelled(&self, underlying: &str) -> String {
        match self {
            Self::Future { expiry } => format!("{underlying} {expiry} FUT"),
            Self::Option {
                expiry,
                side,
                strike,
            } => {
                let (rupees, paise) = (strike / PAISE_OF_A_RUPEE, strike % PAISE_OF_A_RUPEE);
                let side = side.name();
                match paise {
                    0 => format!("{underlying} {expiry} {rupees} {side}"),
                    paise => format!("{underlying} {expiry} {rupees}.{paise:02} {side}"),
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Risk {
    pub price: i64,
    pub delta_micro: i64,
    pub losses: [i64; SCENARIOS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spread {
    pub near: Date,
    pub far: Date,
    pub rate: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commodity {
    pub price: i64,
    pub spreads: Vec<Spread>,
    pub contracts: Vec<(Contract, Risk)>,
}

impl Commodity {
    pub fn risk(&self, contract: &Contract) -> Option<&Risk> {
        let place = self
            .contracts
            .binary_search_by_key(contract, |(held, _)| *held)
            .ok()?;
        Some(&self.contracts[place].1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanTable {
    pub created: PrimitiveDateTime,
    pub commodities: BTreeMap<String, Commodity>,
}

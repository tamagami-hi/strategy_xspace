use crate::catalogue::object::Catalogue;
use crate::results::settings::iso_date;
use serde::{Deserialize, Serialize};
use time::Date;

const STOCK: &str = "stock";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitKind {
    Split,
    Bonus,
}

impl SplitKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Split => "split",
            Self::Bonus => "bonus",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Split, Self::Bonus]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockSplit {
    pub id: i64,
    pub symbol: String,
    #[serde(with = "iso_date")]
    pub first_day: Date,
    pub new_shares: i32,
    pub old_shares: i32,
    pub kind: SplitKind,
    pub confirmed: bool,
}

impl StockSplit {
    pub fn words(&self) -> String {
        let (new, old) = (self.new_shares, self.old_shares);
        let ratio = match self.kind {
            SplitKind::Bonus if new > old => format!("{}:{old} bonus", new - old),
            kind => format!("{new}-for-{old} {}", kind.name()),
        };
        format!("{ratio} of {}", self.first_day)
    }

    pub fn scale(&self) -> f64 {
        (f64::from(self.old_shares) / f64::from(self.new_shares)).ln()
    }
}

impl Catalogue {
    pub fn with_splits(mut self, splits: &[StockSplit]) -> Self {
        for entry in self
            .underlyings
            .iter_mut()
            .filter(|entry| entry.kind == STOCK)
        {
            let own = splits.iter().filter(|split| split.symbol == entry.name);
            entry.splits = own.cloned().collect();
            entry.splits.sort_by_key(|split| split.first_day);
        }
        self
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/core/splits.rs"]
mod tests;

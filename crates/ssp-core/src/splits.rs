use crate::catalogue::object::Catalogue;
use crate::results::settings::iso_date;
use serde::{Deserialize, Serialize};
use time::Date;

const STOCK: &str = "stock";
pub const LEAST_STEP: f64 = 0.095;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitEvent {
    Rights,
    Demerger,
}

impl SplitEvent {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rights => "rights",
            Self::Demerger => "demerger",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Rights, Self::Demerger]
            .into_iter()
            .find(|event| event.name() == name)
    }

    fn words(self) -> &'static str {
        match self {
            Self::Rights => "rights issue",
            Self::Demerger => "demerger",
        }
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
    pub kind: Option<SplitKind>,
    pub confirmed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<SplitEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitCause {
    #[serde(with = "iso_date")]
    pub first_day: Date,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dated_too_early: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{why}")]
pub struct Unscaled {
    pub cause: SplitCause,
    pub why: String,
}

impl StockSplit {
    pub fn unscaled(&self, why: String) -> Unscaled {
        let cause = SplitCause {
            first_day: self.first_day,
            dated_too_early: false,
        };
        Unscaled { cause, why }
    }

    pub fn on_its_first_sessions(&self, why: &str) -> String {
        let (symbol, words) = (&self.symbol, self.words());
        format!("{symbol}: on the first sessions of its {words}; {why}")
    }

    pub fn words(&self) -> String {
        let (new, old) = (self.new_shares, self.old_shares);
        let ratio = match (self.event, self.kind) {
            (Some(event), _) => event.words().to_string(),
            (None, Some(SplitKind::Bonus)) if new > old => format!("{}:{old} bonus", new - old),
            _ => format!("{new}-for-{old} {}", self.kind_words()),
        };
        format!("{ratio} of {}", self.first_day)
    }

    pub fn kind_words(&self) -> &'static str {
        let kind = self.kind.map_or("split or bonus", SplitKind::name);
        self.event.map_or(kind, SplitEvent::words)
    }

    pub fn before(&self, why: &str) -> String {
        format!("{}: before its {}; {why}", self.symbol, self.words())
    }

    pub fn on_two_scales(&self) -> String {
        self.before("its shares, futures and options are on two price scales")
    }

    pub fn dated_too_early(&self, ratio: f64) -> Unscaled {
        let why = format!(
            "{}: its future opened at {ratio:.3} times its share, as before its {}, so that row's first day is too early",
            self.symbol,
            self.words()
        );
        let cause = SplitCause {
            first_day: self.first_day,
            dated_too_early: true,
        };
        Unscaled { cause, why }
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
            for instrument in &mut entry.instruments {
                instrument.stand_in_lots(&entry.splits);
            }
        }
        self
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/core/splits.rs"]
mod tests;

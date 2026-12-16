pub mod archive;
pub mod candles;
pub mod index;
pub mod source;

use crate::catalogue::matrix::MatrixDays;
use crate::instrument::InstrumentKey;
use serde::{Deserialize, Serialize};
use time::Date;

pub use index::ScanIndex;
pub use source::{SourceDay, source_of, underlying_of};

#[cfg(test)]
#[path = "../../../../tests/unit/core/scan/support.rs"]
pub(crate) mod support;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScanKind {
    ArchiveChain,
    ArchiveMatrix,
    Candle,
}

impl ScanKind {
    pub const ALL: [Self; 3] = [Self::ArchiveChain, Self::ArchiveMatrix, Self::Candle];

    pub fn name(self) -> &'static str {
        match self {
            Self::ArchiveChain => "archive_chain",
            Self::ArchiveMatrix => "archive_matrix",
            Self::Candle => "candle",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub fn is_archive(self) -> bool {
        self != Self::Candle
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScanState {
    Accepted,
    Refused,
    LeftOut,
}

impl ScanState {
    pub const ALL: [Self; 3] = [Self::Accepted, Self::Refused, Self::LeftOut];

    pub fn name(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Refused => "refused",
            Self::LeftOut => "left_out",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanRecord {
    pub date: Date,
    pub source: String,
    pub kind: ScanKind,
    pub state: ScanState,
    pub reason: Option<String>,
    pub schema_version: Option<u32>,
    pub frames: Option<u64>,
    pub refused_frames: Option<u64>,
    pub duplicates: Option<u64>,
    pub axis_untrusted: Option<bool>,
    pub holdings: Option<Vec<Holding>>,
}

impl ScanRecord {
    pub fn unread(date: Date, source: String, kind: ScanKind, state: ScanState) -> Self {
        Self {
            date,
            source,
            kind,
            state,
            reason: None,
            schema_version: None,
            frames: None,
            refused_frames: None,
            duplicates: None,
            axis_untrusted: None,
            holdings: None,
        }
    }

    pub fn not_accepted(
        date: Date,
        source: String,
        kind: ScanKind,
        state: ScanState,
        reason: String,
    ) -> Self {
        Self {
            reason: Some(reason),
            ..Self::unread(date, source, kind, state)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scanned {
    pub index: ScanIndex,
    pub matrix: MatrixDays,
}

impl Scanned {
    pub fn insert(&mut self, record: &ScanRecord) {
        self.index.insert(record);
        self.matrix.fold(record);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "HoldingText", into = "HoldingText")]
pub struct Holding {
    pub key: InstrumentKey,
    pub kite_token: Option<u64>,
    pub lot: Option<u32>,
}

#[derive(Serialize, Deserialize)]
struct HoldingText {
    key: String,
    lot: Option<u32>,
    kite_token: Option<String>,
}

impl From<Holding> for HoldingText {
    fn from(holding: Holding) -> Self {
        Self {
            key: holding.key.to_string(),
            lot: holding.lot,
            kite_token: holding.kite_token.map(|token| token.to_string()),
        }
    }
}

impl TryFrom<HoldingText> for Holding {
    type Error = String;

    fn try_from(text: HoldingText) -> Result<Self, Self::Error> {
        let key = InstrumentKey::parse(&text.key).map_err(|error| error.to_string())?;
        let kite_token = match text.kite_token {
            None => None,
            Some(token) => Some(
                token
                    .parse()
                    .map_err(|_| format!("the kite token {token:?} is not a number"))?,
            ),
        };
        Ok(Self {
            key,
            kite_token,
            lot: text.lot,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/scan/mod.rs"]
mod tests;

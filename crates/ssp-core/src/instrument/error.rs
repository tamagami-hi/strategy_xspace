use crate::instrument::key::Kind;
use crate::instrument::symbol::Symbol;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("key_unknown_kind: a key begins with IDX, EQ, FUT, OPT, SFUT or SOPT")]
    UnknownKind,
    #[error(
        "key_malformed: a number is not a key; an instrument is named by its key, such as IDX:NSE:NIFTY"
    )]
    NumericId,
    #[error("key_malformed: the {field} is not written as a key writes it")]
    Malformed { field: &'static str },
    #[error("key_out_of_range: the {field} is outside what a key can hold")]
    OutOfRange { field: &'static str },
    #[error(
        "key_kind_mismatch: {} is given as {}, but the exchange classifier {}",
        .name,
        .kind.prefix(),
        held(*.index)
    )]
    KindMismatch {
        name: Symbol,
        kind: Kind,
        index: bool,
    },
}

impl KeyError {
    pub fn code(self) -> &'static str {
        match self {
            Self::UnknownKind => "key_unknown_kind",
            Self::NumericId | Self::Malformed { .. } => "key_malformed",
            Self::OutOfRange { .. } => "key_out_of_range",
            Self::KindMismatch { .. } => "key_kind_mismatch",
        }
    }
}

fn held(index: bool) -> &'static str {
    if index {
        "holds it as an index"
    } else {
        "does not hold it as an index"
    }
}

use std::io;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("the file could not be read: {0}")]
    Read(String),
    #[error("it could not be read: {0}")]
    Unreadable(String),
    #[error("the file's SHA-256 is {found}, its manifest's {manifest}")]
    Hash { found: String, manifest: String },
    #[error("the file is not well-formed XML: {0}")]
    Malformed(String),
    #[error("the file ends before its last element is closed")]
    Truncated,
    #[error("the file holds no {0}")]
    Missing(&'static str),
    #[error("{what} of {of} is \"{found}\", which is not {wanted}")]
    Value {
        what: &'static str,
        of: String,
        found: String,
        wanted: &'static str,
    },
    #[error("{0} has no {1}")]
    Incomplete(String, &'static str),
    #[error("{0} is in the file twice")]
    Twice(String),
    #[error("the file is of {found}, its name of {named}")]
    Date { found: Date, named: Date },
    #[error("the file's isSetl is {found}, which its name's {named} never has")]
    Kind { found: String, named: &'static str },
    #[error("{what} of {of} is {found}, and only {modelled} is modelled")]
    NotModelled {
        what: &'static str,
        of: String,
        found: String,
        modelled: &'static str,
    },
    #[error("the file holds an inter-commodity spread, and none is modelled")]
    InterCommodity,
    #[error("the two ELM files disagree on {0}'s futures")]
    ElmDisagrees(String),
    #[error("the scan tiers of {0} are not one tier, or the file's own day apart from the rest")]
    ScanTiers(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{file}: {refusal}")]
pub struct Refused {
    pub file: String,
    pub refusal: Refusal,
}

pub(super) fn unread(error: &io::Error) -> Refusal {
    match error.kind() {
        io::ErrorKind::NotFound => Refusal::Read(error.to_string()),
        kind => Refusal::Unreadable(kind.to_string()),
    }
}

pub(super) fn not_modelled(
    what: &'static str,
    of: &str,
    found: &str,
    modelled: &'static str,
) -> Refusal {
    Refusal::NotModelled {
        what,
        of: of.to_string(),
        found: found.to_string(),
        modelled,
    }
}

pub(super) fn bad_value(
    what: &'static str,
    of: &str,
    found: &str,
    wanted: &'static str,
) -> Refusal {
    Refusal::Value {
        what,
        of: of.to_string(),
        found: found.to_string(),
        wanted,
    }
}

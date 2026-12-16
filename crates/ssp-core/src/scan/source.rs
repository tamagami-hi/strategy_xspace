use crate::archive::layout::{INDICES, Underlying};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceDay {
    pub underlying: Underlying,
    pub date: Date,
}

pub fn source_of(underlying: Underlying) -> String {
    format!("{INDICES}/{}", underlying.name())
}

pub fn underlying_of(source: &str) -> Option<Underlying> {
    let name = source.strip_prefix(INDICES)?.strip_prefix('/')?;
    Underlying::from_name(name)
}

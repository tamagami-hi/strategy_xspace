use super::{Folders, Given};
use crate::cli::UsageError;
use std::path::PathBuf;

pub(super) const CASES: &str = "--cases";
const PAST: &str = "--past";
const RULE: &str = "--rule";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelsArgs {
    pub folders: Folders,
    pub past: PathBuf,
    pub rule: PathBuf,
    pub cases: PathBuf,
}

pub(super) fn parsed(args: impl Iterator<Item = String>) -> Result<LevelsArgs, UsageError> {
    let mut given = Given::read(args, &[PAST, RULE, CASES])?;
    Ok(LevelsArgs {
        folders: given.folders()?,
        past: PathBuf::from(given.needed(PAST)?),
        rule: PathBuf::from(given.needed(RULE)?),
        cases: PathBuf::from(given.needed(CASES)?),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/cli_whatif_levels.rs"]
mod tests;

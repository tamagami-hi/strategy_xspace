use super::{Folders, Given};
use crate::cli::UsageError;
use std::path::PathBuf;

const PAST: &str = "--past";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarlyArgs {
    pub folders: Folders,
    pub past: PathBuf,
}

pub(super) fn parsed(args: impl Iterator<Item = String>) -> Result<EarlyArgs, UsageError> {
    let mut given = Given::read(args, &[PAST])?;
    Ok(EarlyArgs {
        folders: given.folders()?,
        past: PathBuf::from(given.needed(PAST)?),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/cli_whatif_early.rs"]
mod tests;

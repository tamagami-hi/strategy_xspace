use super::{Folders, Given, bad};
use crate::cli::{UsageError, once, value_of};
use ssp_core::whatif::laid::LaidOn;
use std::path::PathBuf;

const NEW_RULE: &str = "--new-rule";
const COUNT: &str = "--count";
const UNDERLYING: &str = "--underlying";
const ITS_OWN: [&str; 2] = [UNDERLYING, "--rule"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaidArgs {
    pub folders: Folders,
    pub on: LaidOn,
    pub rule: PathBuf,
    pub new_rule: PathBuf,
    pub count: bool,
}

pub(super) fn parsed(mut args: impl Iterator<Item = String>) -> Result<LaidArgs, UsageError> {
    let (mut new_rule, mut count) = (None, None);
    let mut rest = Vec::new();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            NEW_RULE => {
                let value = value_of(&mut args, NEW_RULE)?;
                once(&mut new_rule, PathBuf::from(value), NEW_RULE)?;
            }
            COUNT => once(&mut count, (), COUNT)?,
            _ => rest.push(flag),
        }
    }
    let mut given = Given::read(rest.into_iter(), &ITS_OWN)?;
    let name = given.needed(UNDERLYING)?;
    Ok(LaidArgs {
        folders: given.folders()?,
        on: LaidOn::from_name(&name).ok_or_else(|| bad(UNDERLYING, name))?,
        rule: PathBuf::from(given.needed("--rule")?),
        new_rule: new_rule.ok_or(UsageError::MissingWhatIfFlag(NEW_RULE))?,
        count: count.is_some(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/cli_whatif_laid.rs"]
mod tests;

use crate::cli::{UsageError, once, value_of};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatesArgs {
    pub rates: PathBuf,
    pub admin: PathBuf,
}

pub(crate) fn parse_rates(mut args: impl Iterator<Item = String>) -> Result<RatesArgs, UsageError> {
    let (mut rates, mut admin) = (None, None);
    while let Some(flag) = args.next() {
        let (slot, name) = match flag.as_str() {
            "--rates" => (&mut rates, "--rates"),
            "--admin" => (&mut admin, "--admin"),
            _ => return Err(UsageError::UnknownFlag(flag)),
        };
        let value = value_of(&mut args, name)?;
        once(slot, PathBuf::from(value), name)?;
    }
    Ok(RatesArgs {
        rates: rates.ok_or(UsageError::MissingRatesFlag("--rates"))?,
        admin: admin.ok_or(UsageError::MissingRatesFlag("--admin"))?,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_rates.rs"]
mod tests;

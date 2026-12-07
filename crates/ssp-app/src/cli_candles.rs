use crate::cli::{UsageError, date, once, value_of};
use ssp_core::candles::names::folder_name;
use std::path::PathBuf;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandlesArgs {
    pub candles: PathBuf,
    pub underlying: Option<String>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

pub(crate) fn parse_candles(
    mut args: impl Iterator<Item = String>,
) -> Result<CandlesArgs, UsageError> {
    let (mut candles, mut underlying, mut from, mut to) = (None, None, None, None);
    while let Some(flag) = args.next() {
        let name = match flag.as_str() {
            "--candles" => "--candles",
            "--underlying" => "--underlying",
            "--from" => "--from",
            "--to" => "--to",
            _ => return Err(UsageError::UnknownFlag(flag)),
        };
        let value = value_of(&mut args, name)?;
        match name {
            "--candles" => once(&mut candles, PathBuf::from(value), name)?,
            "--underlying" => once(&mut underlying, folder_name(&value), name)?,
            "--from" => once(&mut from, date(name, value)?, name)?,
            _ => once(&mut to, date(name, value)?, name)?,
        }
    }
    let candles = candles.ok_or(UsageError::MissingCandles)?;
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        return Err(UsageError::FromAfterTo { from, to });
    }
    Ok(CandlesArgs {
        candles,
        underlying,
        from,
        to,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_candles.rs"]
mod tests;

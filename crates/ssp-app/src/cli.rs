use ssp_core::archive::layout::{Underlying, parse_date};
use std::path::PathBuf;
use time::Date;

pub const USAGE: &str = "usage: ssp-app [check decode --archive <dir> [--underlying <NAME>] \
                         [--from YYYY-MM-DD] [--to YYYY-MM-DD] \
                         | check register --archive <dir> --registry <dir>]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Serve,
    CheckDecode(DecodeArgs),
    CheckRegister(RegisterArgs),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeArgs {
    pub archive: PathBuf,
    pub underlying: Option<Underlying>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterArgs {
    pub archive: PathBuf,
    pub registry: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UsageError {
    #[error("unknown command: {0}")]
    UnknownCommand(String),
    #[error("check needs what to check: decode or register")]
    MissingCheck,
    #[error("unknown check: {0}")]
    UnknownCheck(String),
    #[error("unknown flag: {0}")]
    UnknownFlag(String),
    #[error("{0} needs a value")]
    MissingValue(&'static str),
    #[error("{0} is given twice")]
    Repeated(&'static str),
    #[error("check {0} needs --archive")]
    MissingArchive(&'static str),
    #[error("check register needs --registry")]
    MissingRegistry,
    #[error("{0} is not one of the six underlyings: {names}", names = underlying_names())]
    UnknownUnderlying(String),
    #[error("{flag} is not a date (YYYY-MM-DD): {value}")]
    BadDate { flag: &'static str, value: String },
    #[error("--from {from} is after --to {to}")]
    FromAfterTo { from: Date, to: Date },
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, UsageError> {
    let mut args = args.into_iter();
    let Some(command) = args.next() else {
        return Ok(Command::Serve);
    };
    if command != "check" {
        return Err(UsageError::UnknownCommand(command));
    }
    match args.next().as_deref() {
        None => Err(UsageError::MissingCheck),
        Some("decode") => parse_decode(args).map(Command::CheckDecode),
        Some("register") => parse_register(args).map(Command::CheckRegister),
        Some(other) => Err(UsageError::UnknownCheck(other.to_string())),
    }
}

fn parse_decode(mut args: impl Iterator<Item = String>) -> Result<DecodeArgs, UsageError> {
    let mut archive = None;
    let mut underlying = None;
    let mut from = None;
    let mut to = None;
    while let Some(flag) = args.next() {
        let name = match flag.as_str() {
            "--archive" => "--archive",
            "--underlying" => "--underlying",
            "--from" => "--from",
            "--to" => "--to",
            _ => return Err(UsageError::UnknownFlag(flag)),
        };
        let value = value_of(&mut args, name)?;
        match name {
            "--archive" => once(&mut archive, PathBuf::from(value), name)?,
            "--underlying" => once(&mut underlying, known_underlying(value)?, name)?,
            "--from" => once(&mut from, date(name, value)?, name)?,
            _ => once(&mut to, date(name, value)?, name)?,
        }
    }
    let archive = archive.ok_or(UsageError::MissingArchive("decode"))?;
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        return Err(UsageError::FromAfterTo { from, to });
    }
    Ok(DecodeArgs {
        archive,
        underlying,
        from,
        to,
    })
}

fn parse_register(mut args: impl Iterator<Item = String>) -> Result<RegisterArgs, UsageError> {
    let mut archive = None;
    let mut registry = None;
    while let Some(flag) = args.next() {
        let (slot, name) = match flag.as_str() {
            "--archive" => (&mut archive, "--archive"),
            "--registry" => (&mut registry, "--registry"),
            _ => return Err(UsageError::UnknownFlag(flag)),
        };
        let value = value_of(&mut args, name)?;
        once(slot, PathBuf::from(value), name)?;
    }
    Ok(RegisterArgs {
        archive: archive.ok_or(UsageError::MissingArchive("register"))?,
        registry: registry.ok_or(UsageError::MissingRegistry)?,
    })
}

fn value_of(
    args: &mut impl Iterator<Item = String>,
    flag: &'static str,
) -> Result<String, UsageError> {
    args.next()
        .filter(|value| !value.starts_with("--"))
        .ok_or(UsageError::MissingValue(flag))
}

fn once<T>(slot: &mut Option<T>, value: T, flag: &'static str) -> Result<(), UsageError> {
    if slot.replace(value).is_some() {
        return Err(UsageError::Repeated(flag));
    }
    Ok(())
}

fn known_underlying(value: String) -> Result<Underlying, UsageError> {
    Underlying::from_name(&value).ok_or(UsageError::UnknownUnderlying(value))
}

fn underlying_names() -> String {
    Underlying::ALL.map(Underlying::name).join(", ")
}

fn date(flag: &'static str, value: String) -> Result<Date, UsageError> {
    parse_date(&value).ok_or(UsageError::BadDate { flag, value })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/cli.rs"]
mod tests;

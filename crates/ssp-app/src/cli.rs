pub use crate::cli_candles::CandlesArgs;
use crate::cli_candles::parse_candles;
pub use crate::cli_rates::RatesArgs;
use crate::cli_rates::parse_rates;
use crate::cli_run::parse_run;
pub use crate::cli_run::{CandleArgs, RunArgs};
pub use crate::cli_signature::SignatureArgs;
use crate::cli_signature::parse_signature;
use crate::cli_span::parse_span;
pub use crate::cli_span::{LegArg, SpanArgs};
use crate::cli_whatif::parse_whatif;
pub use crate::cli_whatif::{ExamArgs, Folders, MeasureArgs, SpreadsArgs, TimeArgs, WhatIfArgs};
use ssp_core::archive::layout::{NAME_BYTES, Underlying, parse_date};
use ssp_core::store::codec::Codec;
use ssp_core::store::column::Encoding;
use ssp_core::store::layout::{Orientation, SYSTEM_JOB_BYTES};
use std::path::PathBuf;
use time::Date;

pub const USAGE: &str = "usage: ssp-app [check decode --archive <dir> [--underlying <NAME>] \
                         [--from YYYY-MM-DD] [--to YYYY-MM-DD] \
                         | check scan --archive <dir> [--candles <dir>] \
                         | check run --archive <dir> --admin <file> \
                         --strategy <file> --from YYYY-MM-DD --to YYYY-MM-DD --out <dir> \
                         [--adjustment <file>] [--data <dir>] [--cache <dir>] [--attribution] \
                         [--candles <dir> --path <adverse|low_first|high_first> \
                         --slippage-paise <n> [--iv <fyers|black76|black76_frames>] [--delta <black76|fyers>] \
                         [--hybrid [--minutes-first]]] \
                         | check store --archive <dir> --cache <dir> \
                         --underlying <NAME> --from YYYY-MM-DD --to YYYY-MM-DD \
                         --capacity <1024|3600> --codec <lz4|zstd1> \
                         --orientation <security|second> --limit-mib <n> \
                         | check signature --archive <dir> --admin <file> \
                         [--underlying <NAME>] [--from YYYY-MM-DD] [--to YYYY-MM-DD] \
                         | check candles --candles <dir> [--underlying <NAME>] \
                         [--from YYYY-MM-DD] [--to YYYY-MM-DD] \
                         | check span --span <dir> [--from YYYY-MM-DD] [--to YYYY-MM-DD] [--kind <i1|i2|i3|i4|i5|s>] \
                         [--leg <UNDERLYING>:<YYYY-MM-DD>:<strike>:<CE|PE>:<units>]... \
                         [--leg <UNDERLYING>:<YYYY-MM-DD>:FUT:<units>]... \
                         | check rates --rates <dir> --admin <file> \
                         | check whatif measure --candles <dir> --admin <file> --underlying NIFTY \
                         --out <dir> --commit <hash> [--threads <n>] [--choose] \
                         [--bends <file> --rule <file>] [--finer] [--follow] \
                         | check whatif time --candles <dir> --admin <file> --underlying <NIFTY|BANKNIFTY> \
                         --out <dir> --commit <hash> [--threads <n>] [--finer] \
                         | check whatif bend --candles <dir> --admin <file> --underlying NIFTY \
                         --out <dir> --commit <hash> [--threads <n>] [--finer] \
                         | check whatif peak --rule <file> --candles <dir> --admin <file> --out <dir> --commit <hash> [--threads <n>] \
                         | check whatif levels --cases <file> --past <file> --rule <file> --candles <dir> --admin <file> --out <dir> --commit <hash> [--threads <n>] \
                         | check whatif later --rule <file> --candles <dir> --admin <file> \
                         --out <dir> --commit <hash> [--threads <n>] [--finer] [--ceiling] \
                         | check whatif past --candles <dir> --admin <file> --out <dir> --commit <hash> \
                         [--threads <n>] | check whatif early --past <file> --candles <dir> --admin <file> --out <dir> \
                         --commit <hash> [--threads <n>] | check whatif shares --weights <file> --members <file> \
                         --candles <dir> --admin <file> --out <dir> --commit <hash> [--threads <n>] \
                         | check whatif redraw --day <YYYY-MM-DD> --minutes <HH:MM[,HH:MM]...> \
                         --past <file> --rule <file> [--archive <dir>] [--recent <dir>] \
                         [--paths <n>] [--seed <n>] --candles <dir> --admin <file> \
                         --out <dir> --commit <hash> [--threads <n>] \
                         | check whatif paths --past <file> --rule <file> --candles <dir> \
                           --admin <file> --out <dir> --commit <hash> [--threads <n>] \
                           [--days <YYYY-MM-DD[,...]> [--parts <name[,...]>] \
                           [--variant <name>]] [--events <file>] [--shares <dir>] [--paths <n>] [--seed <n>] \
                         | check whatif spreads --archive <dir> --candles <dir> --admin <file> \
                         --underlying NIFTY --out <dir> --commit <hash> [--threads <n>] \
                         | check whatif exam --question <rule_2024|rule_sensex|rule_quotes> \
                         --rule <file> [--archive <dir>] --candles <dir> --admin <file> \
                         --out <dir> --commit <hash> [--threads <n>] [--openings <file> [--open]] \
                         | check whatif laid --underlying <BANKNIFTY|FINNIFTY> --rule <file> \
                         --new-rule <file> --candles <dir> --admin <file> \
                         --out <dir> --commit <hash> [--threads <n>] [--count] \
                         | admin reset-password | admin seed-stock-options | admin fresh-start]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Serve,
    CheckDecode(DecodeArgs),
    CheckScan(ScanArgs),
    CheckRun(RunArgs),
    CheckStore(StoreArgs),
    CheckSignature(SignatureArgs),
    CheckSpan(SpanArgs),
    CheckCandles(CandlesArgs),
    CheckRates(RatesArgs),
    CheckWhatIf(WhatIfArgs),
    AdminResetPassword,
    AdminSeedStockOptions,
    AdminFreshStart,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeArgs {
    pub archive: PathBuf,
    pub underlying: Option<Underlying>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanArgs {
    pub archive: PathBuf,
    pub candles: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreArgs {
    pub archive: PathBuf,
    pub cache: PathBuf,
    pub underlying: Underlying,
    pub from: Date,
    pub to: Date,
    pub encoding: Encoding,
    pub limit_mib: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UsageError {
    #[error("unknown command: {0}")]
    UnknownCommand(String),
    #[error(
        "check needs what to check: decode, scan, run, store, signature, span, candles, rates or whatif"
    )]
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
    #[error("check run needs {0}")]
    MissingRunFlag(&'static str),
    #[error("check store needs {0}")]
    MissingStoreFlag(&'static str),
    #[error("check signature needs --admin: a day's window is its session row")]
    MissingSignatureAdmin,
    #[error("check span needs --span")]
    MissingSpan,
    #[error("check rates needs {0}")]
    MissingRatesFlag(&'static str),
    #[error(
        "check whatif needs what to do: measure, time, bend, peak, later, past, redraw, paths, spreads, exam or laid"
    )]
    MissingWhatIf,
    #[error(
        "check whatif does not know {0}: measure, time, bend, peak, later, past, redraw, paths, spreads, exam or laid"
    )]
    UnknownWhatIf(String),
    #[error("check whatif needs {0}")]
    MissingWhatIfFlag(&'static str),
    #[error(
        "{0} is not measured on: the rule is made on NIFTY, BANKNIFTY only proves the clock in \
         check whatif time, and SENSEX is an exam"
    )]
    NotMeasured(String),
    #[error("{0} is no question an exam of the rule asks: rule_2024, rule_sensex or rule_quotes")]
    NotAQuestion(String),
    #[error("--choose keeps a rule for the clock that learns, and --clock-all-alike has another")]
    NoRuleOnAnotherClock,
    #[error("{flag} does not take {value}")]
    BadWhatIfValue { flag: &'static str, value: String },
    #[error("check candles needs --candles")]
    MissingCandles,
    #[error("check run --attribution reads the archive's quotes, which a --candles run has not")]
    AttributionOnCandles,
    #[error("--kind is none of i1, i2, i3, i4, i5 or s: {0}")]
    BadKind(String),
    #[error("--leg is not a contract and its units, such as NIFTY:2026-11-09:24000:CE:-65: {0}")]
    BadLeg(String),
    #[error("{flag} does not take {value}")]
    BadStoreValue { flag: &'static str, value: String },
    #[error(
        "{0} is not an underlying's name: capital letters and digits, 1 to {most} bytes",
        most = NAME_BYTES
    )]
    NotAnUnderlyingName(String),
    #[error("{flag} is not a date (YYYY-MM-DD): {value}")]
    BadDate { flag: &'static str, value: String },
    #[error("--from {from} is after --to {to}")]
    FromAfterTo { from: Date, to: Date },
    #[error("admin needs what to do: reset-password, seed-stock-options or fresh-start")]
    MissingAdminAction,
    #[error("unknown admin action: {0}")]
    UnknownAdminAction(String),
    #[error("admin reset-password takes no argument: the password is typed at its prompt")]
    PasswordArgument,
    #[error("admin seed-stock-options takes no argument")]
    SeedArgument,
    #[error("admin fresh-start takes no argument")]
    FreshStartArgument,
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, UsageError> {
    let mut args = args.into_iter();
    let Some(command) = args.next() else {
        return Ok(Command::Serve);
    };
    match command.as_str() {
        "check" => parse_check(args),
        "admin" => parse_admin(args),
        _ => Err(UsageError::UnknownCommand(command)),
    }
}

fn parse_check(mut args: impl Iterator<Item = String>) -> Result<Command, UsageError> {
    match args.next().as_deref() {
        None => Err(UsageError::MissingCheck),
        Some("decode") => parse_decode(args, "decode").map(Command::CheckDecode),
        Some("scan") => parse_scan(args).map(Command::CheckScan),
        Some("run") => parse_run(args).map(Command::CheckRun),
        Some("store") => parse_store(args).map(Command::CheckStore),
        Some("signature") => parse_signature(args).map(Command::CheckSignature),
        Some("span") => parse_span(args).map(Command::CheckSpan),
        Some("candles") => parse_candles(args).map(Command::CheckCandles),
        Some("rates") => parse_rates(args).map(Command::CheckRates),
        Some("whatif") => parse_whatif(args).map(Command::CheckWhatIf),
        Some(other) => Err(UsageError::UnknownCheck(other.to_string())),
    }
}

fn parse_admin(mut args: impl Iterator<Item = String>) -> Result<Command, UsageError> {
    match args.next().as_deref() {
        None => Err(UsageError::MissingAdminAction),
        Some("reset-password") if args.next().is_some() => Err(UsageError::PasswordArgument),
        Some("reset-password") => Ok(Command::AdminResetPassword),
        Some("seed-stock-options") if args.next().is_some() => Err(UsageError::SeedArgument),
        Some("seed-stock-options") => Ok(Command::AdminSeedStockOptions),
        Some("fresh-start") if args.next().is_some() => Err(UsageError::FreshStartArgument),
        Some("fresh-start") => Ok(Command::AdminFreshStart),
        Some(other) => Err(UsageError::UnknownAdminAction(other.to_string())),
    }
}

pub(crate) fn parse_decode(
    mut args: impl Iterator<Item = String>,
    check: &'static str,
) -> Result<DecodeArgs, UsageError> {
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
            "--underlying" => once(&mut underlying, underlying_named(value)?, name)?,
            "--from" => once(&mut from, date(name, value)?, name)?,
            _ => once(&mut to, date(name, value)?, name)?,
        }
    }
    let archive = archive.ok_or(UsageError::MissingArchive(check))?;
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

fn parse_scan(mut args: impl Iterator<Item = String>) -> Result<ScanArgs, UsageError> {
    let (mut archive, mut candles) = (None, None);
    while let Some(flag) = args.next() {
        let (slot, name) = match flag.as_str() {
            "--archive" => (&mut archive, "--archive"),
            "--candles" => (&mut candles, "--candles"),
            _ => return Err(UsageError::UnknownFlag(flag)),
        };
        let value = value_of(&mut args, name)?;
        once(slot, PathBuf::from(value), name)?;
    }
    let archive = archive.ok_or(UsageError::MissingArchive("scan"))?;
    Ok(ScanArgs { archive, candles })
}

fn parse_store(mut args: impl Iterator<Item = String>) -> Result<StoreArgs, UsageError> {
    let mut values: [Option<String>; STORE_FLAGS.len()] = Default::default();
    while let Some(flag) = args.next() {
        let Some(at) = STORE_FLAGS.iter().position(|name| *name == flag) else {
            return Err(UsageError::UnknownFlag(flag));
        };
        let value = value_of(&mut args, STORE_FLAGS[at])?;
        once(&mut values[at], value, STORE_FLAGS[at])?;
    }
    let mut given = values
        .into_iter()
        .zip(STORE_FLAGS)
        .map(|(value, flag)| value.ok_or(UsageError::MissingStoreFlag(flag)));
    let mut next = || given.next().expect("one value per flag");
    let (archive, cache) = (next()?, next()?);
    let underlying = underlying_named(next()?)?;
    let (from, to) = (date("--from", next()?)?, date("--to", next()?)?);
    if from > to {
        return Err(UsageError::FromAfterTo { from, to });
    }
    let bad = |flag: &'static str, value: String| UsageError::BadStoreValue { flag, value };
    let capacity = next()?;
    let capacity = match capacity.as_str() {
        "1024" => 1024,
        "3600" => 3600,
        _ => return Err(bad("--capacity", capacity)),
    };
    let codec = next()?;
    let codec = match codec.as_str() {
        "lz4" => Codec::Lz4,
        "zstd1" => Codec::ZstdLevel1,
        _ => return Err(bad("--codec", codec)),
    };
    let orientation = next()?;
    let orientation = match orientation.as_str() {
        "security" => Orientation::SecurityMajor,
        "second" => Orientation::SecondMajor,
        _ => return Err(bad("--orientation", orientation)),
    };
    let limit = next()?;
    let limit_mib = limit
        .parse()
        .ok()
        .filter(|mib| (1..=SYSTEM_JOB_BYTES >> 20).contains(mib))
        .ok_or_else(|| bad("--limit-mib", limit))?;
    Ok(StoreArgs {
        archive: PathBuf::from(archive),
        cache: PathBuf::from(cache),
        underlying,
        from,
        to,
        encoding: Encoding {
            capacity,
            orientation,
            codec,
        },
        limit_mib,
    })
}

const STORE_FLAGS: [&str; 9] = [
    "--archive",
    "--cache",
    "--underlying",
    "--from",
    "--to",
    "--capacity",
    "--codec",
    "--orientation",
    "--limit-mib",
];

pub(crate) fn value_of(
    args: &mut impl Iterator<Item = String>,
    flag: &'static str,
) -> Result<String, UsageError> {
    args.next()
        .filter(|value| !value.starts_with("--"))
        .ok_or(UsageError::MissingValue(flag))
}

pub(crate) fn once<T>(
    slot: &mut Option<T>,
    value: T,
    flag: &'static str,
) -> Result<(), UsageError> {
    if slot.replace(value).is_some() {
        return Err(UsageError::Repeated(flag));
    }
    Ok(())
}

fn underlying_named(value: String) -> Result<Underlying, UsageError> {
    Underlying::from_name(&value).ok_or(UsageError::NotAnUnderlyingName(value))
}

pub(crate) fn date(flag: &'static str, value: String) -> Result<Date, UsageError> {
    parse_date(&value).ok_or(UsageError::BadDate { flag, value })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/cli.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_run.rs"]
mod run_tests;

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_store.rs"]
mod store_tests;

use crate::cli::{UsageError, date, once, value_of};
use ssp_core::archive::layout::parse_date;
use ssp_core::results::trades::OptionType;
use ssp_core::span::name::Kind;
use ssp_core::span::table::Contract;
use ssp_core::spec::decimal::scaled;
use std::path::PathBuf;
use time::Date;

const PAISE_PLACES: usize = 2;
const FUTURE: &str = "FUT";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegArg {
    pub underlying: String,
    pub contract: Contract,
    pub units: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanArgs {
    pub span: PathBuf,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub kind: Option<Kind>,
    pub legs: Vec<LegArg>,
}

pub(crate) fn parse_span(mut args: impl Iterator<Item = String>) -> Result<SpanArgs, UsageError> {
    let (mut span, mut from, mut to, mut kind) = (None, None, None, None);
    let mut legs = Vec::new();
    while let Some(flag) = args.next() {
        let name = match flag.as_str() {
            "--span" => "--span",
            "--from" => "--from",
            "--to" => "--to",
            "--kind" => "--kind",
            "--leg" => "--leg",
            _ => return Err(UsageError::UnknownFlag(flag)),
        };
        let value = value_of(&mut args, name)?;
        match name {
            "--span" => once(&mut span, PathBuf::from(value), name)?,
            "--from" => once(&mut from, date(name, value)?, name)?,
            "--to" => once(&mut to, date(name, value)?, name)?,
            "--kind" => once(&mut kind, kind_of(value)?, name)?,
            _ => legs.push(leg_of(&value).ok_or(UsageError::BadLeg(value))?),
        }
    }
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        return Err(UsageError::FromAfterTo { from, to });
    }
    Ok(SpanArgs {
        span: span.ok_or(UsageError::MissingSpan)?,
        from,
        to,
        kind,
        legs,
    })
}

fn kind_of(value: String) -> Result<Kind, UsageError> {
    Kind::from_name(&value).ok_or(UsageError::BadKind(value))
}

fn leg_of(text: &str) -> Option<LegArg> {
    let fields: Vec<&str> = text.split(':').collect();
    let (underlying, contract, units) = match fields.as_slice() {
        [underlying, expiry, FUTURE, units] => {
            let expiry = parse_date(expiry)?;
            (underlying, Contract::Future { expiry }, units)
        }
        [underlying, expiry, strike, side, units] => {
            let strike = scaled(strike, PAISE_PLACES)
                .ok()
                .filter(|paise| *paise > 0)?;
            let contract = Contract::Option {
                expiry: parse_date(expiry)?,
                side: OptionType::from_name(side)?,
                strike,
            };
            (underlying, contract, units)
        }
        _ => return None,
    };
    let units: i64 = units.parse().ok().filter(|units| *units != 0)?;
    (!underlying.is_empty()).then(|| LegArg {
        underlying: underlying.to_string(),
        contract,
        units,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_span.rs"]
mod tests;

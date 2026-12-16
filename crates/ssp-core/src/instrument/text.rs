use crate::archive::layout::parse_date;
use crate::instrument::error::KeyError;
use crate::instrument::key::{Exchange, InstrumentKey, Kind, OptionSide};
use std::fmt;
use time::Date;

const SEPARATOR: char = ':';
const MOST_FIELDS: usize = 6;

impl fmt::Display for InstrumentKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}{SEPARATOR}{}{SEPARATOR}{}",
            self.kind().prefix(),
            self.exchange().name(),
            self.name()
        )?;
        if let Some(expiry) = self.expiry() {
            write!(
                formatter,
                "{SEPARATOR}{:04}-{:02}-{:02}",
                expiry.year(),
                u8::from(expiry.month()),
                expiry.day()
            )?;
        }
        if self.side() != OptionSide::None {
            write!(
                formatter,
                "{SEPARATOR}{}{SEPARATOR}{}",
                self.strike_paise(),
                self.side().name()
            )?;
        }
        Ok(())
    }
}

impl InstrumentKey {
    pub fn parse(text: &str) -> Result<Self, KeyError> {
        if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(KeyError::NumericId);
        }
        let prefix = text.split(SEPARATOR).next().unwrap_or_default();
        let kind = Kind::from_prefix(prefix).ok_or(KeyError::UnknownKind)?;
        let fields = split(text, field_count(kind))?;
        let exchange =
            Exchange::from_name(fields[1]).ok_or(KeyError::Malformed { field: "exchange" })?;
        let expiry = fields.get(3).map(|text| expiry(text)).transpose()?;
        let strike_paise = fields.get(4).map(|text| strike(text)).transpose()?;
        let side = fields.get(5).map(|text| side(text)).transpose()?;
        Self::new(
            kind,
            exchange,
            fields[2],
            expiry,
            strike_paise.unwrap_or(0),
            side.unwrap_or(OptionSide::None),
        )
    }
}

fn field_count(kind: Kind) -> usize {
    match (kind.is_derivative(), kind.is_option()) {
        (false, _) => 3,
        (true, false) => 4,
        (true, true) => MOST_FIELDS,
    }
}

fn split(text: &str, count: usize) -> Result<Vec<&str>, KeyError> {
    let fields: Vec<&str> = text.splitn(MOST_FIELDS + 1, SEPARATOR).collect();
    if fields.len() != count {
        return Err(KeyError::Malformed { field: "fields" });
    }
    Ok(fields)
}

fn expiry(text: &str) -> Result<Date, KeyError> {
    parse_date(text).ok_or(KeyError::Malformed { field: "expiry" })
}

fn strike(text: &str) -> Result<i64, KeyError> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits || (text.len() > 1 && text.starts_with('0')) {
        return Err(KeyError::Malformed {
            field: "strike_paise",
        });
    }
    text.parse::<u32>()
        .map(i64::from)
        .map_err(|_| KeyError::OutOfRange {
            field: "strike_paise",
        })
}

fn side(text: &str) -> Result<OptionSide, KeyError> {
    [OptionSide::Ce, OptionSide::Pe]
        .into_iter()
        .find(|side| side.name() == text)
        .ok_or(KeyError::Malformed { field: "side" })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/instrument/text.rs"]
mod tests;

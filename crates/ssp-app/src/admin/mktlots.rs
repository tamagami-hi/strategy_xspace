use crate::admin::lots::valid_underlying;
use std::collections::BTreeSet;
use time::{Date, Month};

const STOCK_SECTION: &str = "Derivatives on Individual Securities";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedLot {
    pub symbol: String,
    pub month: String,
    pub first_expiry: Date,
    pub lot_size: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mktlots {
    pub lots: Vec<ImportedLot>,
    pub months: Vec<String>,
    pub index_rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MktlotsError {
    #[error("not NSE's fo_mktlots.csv: expected an UNDERLYING,SYMBOL header")]
    NotTheFile,
    #[error("the file has no \"Derivatives on Individual Securities\" section, so no stock lot")]
    NoStockSection,
    #[error("line {line}: contract month {text:?} is not a unique MMM-YY month")]
    BadMonth { line: usize, text: String },
    #[error("line {line}: {symbol}'s {month} lot is {text:?}, not a whole number from 1")]
    BadLot {
        line: usize,
        symbol: String,
        month: String,
        text: String,
    },
    #[error("line {line}: {symbol} has a lot under a column with no contract month")]
    NoMonth { line: usize, symbol: String },
    #[error("line {line}: symbol {text:?} needs 1 to 64 characters, with no space or colon")]
    BadSymbol { line: usize, text: String },
    #[error("line {line}: symbol {symbol} is repeated")]
    Repeated { line: usize, symbol: String },
    #[error("line {line}: malformed CSV quoting")]
    BadCsv { line: usize },
}

fn record(text: &str, line: usize) -> Result<Vec<String>, MktlotsError> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    let mut closed = false;
    while let Some(character) = chars.next() {
        if quoted {
            if character != '"' {
                field.push(character);
            } else if chars.next_if_eq(&'"').is_some() {
                field.push('"');
            } else {
                quoted = false;
                closed = true;
            }
        } else if character == ',' {
            fields.push(field.trim().to_string());
            field.clear();
            closed = false;
        } else if character == '"' && field.trim().is_empty() && !closed {
            field.clear();
            quoted = true;
        } else if character == '"' || (closed && !character.is_whitespace()) {
            return Err(MktlotsError::BadCsv { line });
        } else {
            field.push(character);
        }
    }
    if quoted {
        return Err(MktlotsError::BadCsv { line });
    }
    fields.push(field.trim().to_string());
    Ok(fields)
}

fn month_date(text: &str) -> Option<Date> {
    let (month, year) = text.split_once('-')?;
    if month.len() != 3 || year.len() != 2 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let months = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ];
    let number = months.iter().position(|name| *name == month)? + 1;
    let month = Month::try_from(number as u8).ok()?;
    let year = 2000 + year.parse::<i32>().ok()?;
    Date::from_calendar_date(year, month, 1).ok()
}

fn contract_months(fields: &[String], line: usize) -> Result<Vec<Option<Date>>, MktlotsError> {
    if fields
        .get(1)
        .is_none_or(|symbol| !symbol.eq_ignore_ascii_case("symbol"))
    {
        return Err(MktlotsError::NotTheFile);
    }
    let mut seen = BTreeSet::new();
    let mut dates = Vec::new();
    for text in fields.iter().skip(2) {
        if text.is_empty() {
            dates.push(None);
            continue;
        }
        let date = month_date(text)
            .filter(|date| seen.insert(*date))
            .ok_or_else(|| MktlotsError::BadMonth {
                line,
                text: text.clone(),
            })?;
        dates.push(Some(date));
    }
    if seen.is_empty() {
        return Err(MktlotsError::BadMonth {
            line,
            text: String::new(),
        });
    }
    Ok(dates)
}

fn stock_lots(
    fields: &[String],
    header: &[String],
    dates: &[Option<Date>],
    line: usize,
    seen: &mut BTreeSet<String>,
) -> Result<Vec<ImportedLot>, MktlotsError> {
    let symbol = fields.get(1).map(String::as_str).unwrap_or_default();
    if !valid_underlying(symbol) {
        return Err(MktlotsError::BadSymbol {
            line,
            text: symbol.to_string(),
        });
    }
    if !seen.insert(symbol.to_string()) {
        return Err(MktlotsError::Repeated {
            line,
            symbol: symbol.to_string(),
        });
    }
    let mut lots = Vec::new();
    for (column, text) in fields.iter().skip(2).enumerate() {
        if text.is_empty() {
            continue;
        }
        let first_expiry =
            dates
                .get(column)
                .copied()
                .flatten()
                .ok_or_else(|| MktlotsError::NoMonth {
                    line,
                    symbol: symbol.to_string(),
                })?;
        let month = &header[column + 2];
        let lot_size = text
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| text.parse::<i32>().ok())
            .flatten()
            .filter(|lot| *lot > 0)
            .ok_or_else(|| MktlotsError::BadLot {
                line,
                symbol: symbol.to_string(),
                month: month.clone(),
                text: text.clone(),
            })?;
        lots.push(ImportedLot {
            symbol: symbol.to_string(),
            month: month.clone(),
            first_expiry,
            lot_size,
        });
    }
    Ok(lots)
}

pub fn parse(text: &str) -> Result<Mktlots, MktlotsError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut records = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty());
    let (number, first) = records.next().ok_or(MktlotsError::NotTheFile)?;
    let header = record(first, number + 1)?;
    if header.first().is_none_or(|name| name != "UNDERLYING")
        || header.get(1).is_none_or(|symbol| symbol != "SYMBOL")
    {
        return Err(MktlotsError::NotTheFile);
    }
    let mut parsed = Mktlots::default();
    let mut stock_header = None;
    let mut dates = Vec::new();
    let mut seen = BTreeSet::new();
    for (number, text) in records {
        let line = number + 1;
        let fields = record(text, line)?;
        if fields.iter().all(String::is_empty) {
            continue;
        }
        if stock_header.is_none() && fields.first().is_some_and(|name| name == STOCK_SECTION) {
            dates = contract_months(&fields, line)?;
            parsed.months = fields
                .iter()
                .skip(2)
                .filter(|month| !month.is_empty())
                .cloned()
                .collect();
            stock_header = Some(fields);
        } else if let Some(header) = &stock_header {
            parsed
                .lots
                .extend(stock_lots(&fields, header, &dates, line, &mut seen)?);
        } else {
            parsed.index_rows += 1;
        }
    }
    stock_header.ok_or(MktlotsError::NoStockSection)?;
    Ok(parsed)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/admin/mktlots.rs"]
mod tests;

use super::super::refusal::{Refusal, bad_value};
use super::{day_of, rate, unreadable};
use csv::{ReaderBuilder, StringRecord};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use time::Date;

const COLUMNS: usize = 6;
const DATE_COLUMN: usize = 4;
const DATE_HEADING: &str = "Additional ELM% for Trade Date ";
const OF_FUTURES: &str = "OTH";
const DEEP_OPTIONS: &str = "OTM";

pub(super) fn read(
    source: impl Read,
    date: Date,
    wanted: &BTreeSet<String>,
) -> Result<BTreeMap<String, i64>, Refusal> {
    let mut reader = ReaderBuilder::new().from_reader(source);
    let found = trade_date(reader.headers().map_err(unreadable)?)?;
    if found != date {
        return Err(Refusal::Date { found, named: date });
    }
    let mut rates = BTreeMap::new();
    let mut row = StringRecord::new();
    while reader.read_record(&mut row).map_err(unreadable)? {
        let symbol = &row[1];
        match &row[2] {
            OF_FUTURES if wanted.contains(symbol) => {
                if rates.insert(symbol.to_string(), total(&row)?).is_some() {
                    return Err(Refusal::Twice(format!("{symbol}'s ELM")));
                }
            }
            OF_FUTURES | DEEP_OPTIONS => {}
            kind => {
                return Err(bad_value(
                    "the ELM's instrument type",
                    symbol,
                    kind,
                    "OTH or OTM",
                ));
            }
        }
    }
    Ok(rates)
}

fn trade_date(headings: &StringRecord) -> Result<Date, Refusal> {
    if headings.len() != COLUMNS {
        return Err(Refusal::Missing("trade date in the stock ELM's heading"));
    }
    headings[DATE_COLUMN]
        .strip_prefix(DATE_HEADING)
        .and_then(day_of)
        .ok_or(Refusal::Missing("trade date in the stock ELM's heading"))
}

fn total(row: &StringRecord) -> Result<i64, Refusal> {
    let symbol = &row[1];
    let parts = rate(&row[3], symbol)? + rate(&row[4], symbol)?;
    let total = rate(&row[5], symbol)?;
    match parts == total {
        true => Ok(total),
        false => Err(bad_value(
            "the total ELM",
            symbol,
            &row[5],
            "its normal plus its additional",
        )),
    }
}

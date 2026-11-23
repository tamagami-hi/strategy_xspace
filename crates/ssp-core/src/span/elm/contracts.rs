use super::super::refusal::{Refusal, bad_value};
use super::super::table::Contract;
use super::{day_of, nothing_more, rate, unreadable};
use crate::results::trades::OptionType;
use crate::spec::decimal::scaled;
use csv::{ReaderBuilder, StringRecord};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

const COLUMNS: usize = 7;
const PAISE_PLACES: usize = 2;
const FUTURE: &str = "XX";
const NO_STRIKE: &str = "-1";

pub(super) fn read(
    source: impl Read,
    wanted: &BTreeSet<String>,
) -> Result<BTreeMap<(String, Contract), i64>, Refusal> {
    let mut reader = ReaderBuilder::new().has_headers(false).from_reader(source);
    let mut found = BTreeMap::new();
    let mut row = StringRecord::new();
    while reader.read_record(&mut row).map_err(unreadable)? {
        if row.len() != COLUMNS {
            return Err(Refusal::Read(format!(
                "a contract row has {} columns, not {COLUMNS}",
                row.len()
            )));
        }
        let symbol = &row[1];
        if !wanted.contains(symbol) {
            continue;
        }
        nothing_more(&row[5], symbol)?;
        let held = (symbol.to_string(), contract(&row)?);
        let rate = rate(&row[6], symbol)?;
        if let Some((symbol, contract)) = twice(&mut found, held, rate) {
            return Err(Refusal::Twice(format!("{symbol}'s ELM of {contract:?}")));
        }
    }
    Ok(found)
}

fn twice(
    found: &mut BTreeMap<(String, Contract), i64>,
    held: (String, Contract),
    rate: i64,
) -> Option<(String, Contract)> {
    found.insert(held.clone(), rate).map(|_| held)
}

fn contract(row: &StringRecord) -> Result<Contract, Refusal> {
    let symbol = &row[1];
    let expiry = day_of(&row[2])
        .ok_or_else(|| bad_value("an expiry", symbol, &row[2], "a date written DD-MMM-YYYY"))?;
    let side = match (&row[4], &row[3]) {
        (FUTURE, NO_STRIKE) => return Ok(Contract::Future { expiry }),
        ("CE", _) => OptionType::Ce,
        ("PE", _) => OptionType::Pe,
        (kind, _) => return Err(bad_value("the option type", symbol, kind, "CE, PE or XX")),
    };
    let strike = scaled(&row[3], PAISE_PLACES)
        .map_err(|_| bad_value("a strike", symbol, &row[3], "an amount of whole paise"))?;
    Ok(Contract::Option {
        expiry,
        side,
        strike,
    })
}

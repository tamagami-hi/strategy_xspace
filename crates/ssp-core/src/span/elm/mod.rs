mod contracts;
mod stocks;
pub mod stored;

use super::refusal::{Refusal, bad_value, not_modelled};
use super::table::Contract;
use crate::spec::decimal::scaled;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use time::Date;
use time::macros::format_description;

pub const ONE_PPM: i128 = 1_000_000;
const PERCENT_TO_PPM_PLACES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ElmDay {
    contracts: Option<BTreeMap<(String, Contract), i64>>,
    stocks: Option<BTreeMap<String, i64>>,
}

impl ElmDay {
    pub fn read_contracts(
        &mut self,
        source: impl Read,
        wanted: &BTreeSet<String>,
    ) -> Result<(), Refusal> {
        self.contracts = Some(contracts::read(source, wanted)?);
        self.agree()
    }

    pub fn read_stocks(
        &mut self,
        source: impl Read,
        date: Date,
        wanted: &BTreeSet<String>,
    ) -> Result<(), Refusal> {
        self.stocks = Some(stocks::read(source, date, wanted)?);
        self.agree()
    }

    pub fn rate_ppm(&self, symbol: &str, contract: &Contract) -> Option<i64> {
        match &self.contracts {
            Some(contracts) => contracts.get(&(symbol.to_string(), *contract)).copied(),
            None => self.stock_future(symbol, contract),
        }
    }

    fn stock_future(&self, symbol: &str, contract: &Contract) -> Option<i64> {
        match contract {
            Contract::Future { .. } => self.stocks.as_ref()?.get(symbol).copied(),
            Contract::Option { .. } => None,
        }
    }

    fn agree(&self) -> Result<(), Refusal> {
        for ((symbol, contract), rate) in self.contracts.iter().flatten() {
            let other = self.stock_future(symbol, contract);
            if other.is_some_and(|other| other != *rate) {
                return Err(Refusal::ElmDisagrees(symbol.clone()));
            }
        }
        Ok(())
    }
}

fn unreadable(error: csv::Error) -> Refusal {
    Refusal::Read(error.to_string())
}

fn rate(text: &str, of: &str) -> Result<i64, Refusal> {
    match scaled(text, PERCENT_TO_PPM_PLACES) {
        Ok(rate) if rate >= 0 => Ok(rate),
        _ => Err(bad_value(
            "an ELM rate",
            of,
            text,
            "a percentage of 0 or more",
        )),
    }
}

fn day_of(text: &str) -> Option<Date> {
    let format = format_description!("[day]-[month repr:short case_sensitive:false]-[year]");
    Date::parse(text, &format).ok()
}

fn nothing_more(text: &str, of: &str) -> Result<(), Refusal> {
    match scaled(text, PERCENT_TO_PPM_PLACES) {
        Ok(0) => Ok(()),
        _ => Err(not_modelled(
            "the contract file's sixth column",
            of,
            text,
            "0",
        )),
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/span/elm/days.rs"]
mod days;
#[cfg(test)]
#[path = "../../../../../tests/unit/core/span/elm/refusals.rs"]
mod refusals;

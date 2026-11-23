use super::name::compact_date;
use super::refusal::{Refusal, bad_value, not_modelled};
use super::table::{Contract, Risk, SCENARIOS};
use super::tag::Tag;
use crate::results::trades::OptionType;
use crate::spec::decimal::scaled;
use std::collections::BTreeMap;
use time::Date;

const PAISE_PLACES: usize = 2;
const DELTA_PLACES: usize = 6;
const ONE_MICRO: i64 = 1_000_000;

#[derive(Debug, Default)]
pub(super) struct Drafted {
    pub(super) price: Option<i64>,
    pub(super) contracts: Vec<(Contract, Risk)>,
}

#[derive(Debug, Default)]
pub(super) struct Portfolios {
    pub(super) found: BTreeMap<String, Drafted>,
    symbol: String,
    expiry: Option<Date>,
    strike: Option<i64>,
    side: Option<OptionType>,
    price: Option<i64>,
    delta: Option<i64>,
    losses: Vec<i64>,
}

pub(super) fn paise(text: &str, what: &'static str, of: &str) -> Result<i64, Refusal> {
    scaled(text, PAISE_PLACES).map_err(|_| bad_value(what, of, text, "an amount of whole paise"))
}

pub(super) fn date(text: &str, what: &'static str, of: &str) -> Result<Date, Refusal> {
    compact_date(text).ok_or_else(|| bad_value(what, of, text, "a date written YYYYMMDD"))
}

pub(super) fn one(text: &str, what: &'static str, of: &str) -> Result<(), Refusal> {
    match scaled(text, DELTA_PLACES) {
        Ok(ONE_MICRO) => Ok(()),
        _ => Err(not_modelled(what, of, text, "1")),
    }
}

fn side(text: &str, of: &str) -> Result<OptionType, Refusal> {
    match text {
        "C" => Ok(OptionType::Ce),
        "P" => Ok(OptionType::Pe),
        _ => Err(bad_value("the side", of, text, "C or P")),
    }
}

impl Portfolios {
    pub(super) fn opened(&mut self, path: &[Tag]) {
        match path {
            [.., Tag::PhyPf | Tag::FutPf | Tag::OopPf] => self.symbol.clear(),
            [.., Tag::Series] => self.expiry = None,
            [.., Tag::Fut] => {
                self.expiry = None;
                self.clear_contract();
            }
            [.., Tag::Phy | Tag::Opt] => self.clear_contract(),
            _ => {}
        }
    }

    fn clear_contract(&mut self) {
        self.strike = None;
        self.side = None;
        self.price = None;
        self.delta = None;
        self.losses.clear();
    }

    pub(super) fn closed(&mut self, path: &[Tag], text: &str) -> Result<(), Refusal> {
        match path {
            [.., Tag::Ra, Tag::A] => {
                self.losses
                    .push(paise(text, "a scenario's loss", &self.symbol)?)
            }
            [.., Tag::Ra, Tag::D] => self.delta = Some(self.delta_of(text)?),
            [.., Tag::PhyPf | Tag::FutPf | Tag::OopPf, Tag::PfCode] => {
                self.symbol = text.to_string();
            }
            [
                ..,
                Tag::PhyPf | Tag::FutPf | Tag::OopPf | Tag::Phy | Tag::Fut | Tag::Series,
                Tag::Cvf,
            ] => one(text, "the contract value factor", &self.symbol)?,
            [.., Tag::Phy | Tag::Fut | Tag::Series, Tag::Sc] => {
                one(text, "the scaling factor", &self.symbol)?;
            }
            [.., Tag::Fut | Tag::Series, Tag::Pe] => {
                self.expiry = Some(date(text, "an expiry", &self.symbol)?);
            }
            [.., Tag::Phy | Tag::Fut | Tag::Opt, Tag::P] => {
                self.price = Some(paise(text, "a price", &self.symbol)?);
            }
            [.., Tag::Opt, Tag::K] => {
                self.strike = Some(paise(text, "a strike", &self.symbol)?);
            }
            [.., Tag::Opt, Tag::O] => self.side = Some(side(text, &self.symbol)?),
            [.., Tag::Phy] => self.underlying()?,
            [.., Tag::Fut] => self.future()?,
            [.., Tag::Opt] => self.option()?,
            _ => {}
        }
        Ok(())
    }

    fn delta_of(&self, text: &str) -> Result<i64, Refusal> {
        scaled(text, DELTA_PLACES)
            .map_err(|_| bad_value("a composite delta", &self.symbol, text, "a decimal"))
    }

    fn needed<T>(&self, value: Option<T>, what: &'static str) -> Result<T, Refusal> {
        value.ok_or_else(|| Refusal::Incomplete(format!("a contract of {}", self.symbol), what))
    }

    fn drafted(&mut self) -> Result<&mut Drafted, Refusal> {
        if self.symbol.is_empty() {
            return Err(Refusal::Missing("portfolio code"));
        }
        Ok(self.found.entry(self.symbol.clone()).or_default())
    }

    fn underlying(&mut self) -> Result<(), Refusal> {
        let price = self.needed(self.price, "price")?;
        let symbol = self.symbol.clone();
        match self.drafted()?.price.replace(price) {
            None => Ok(()),
            Some(_) => Err(Refusal::Twice(format!("{symbol}'s underlying"))),
        }
    }

    fn risk(&self) -> Result<Risk, Refusal> {
        Ok(Risk {
            price: self.needed(self.price, "price")?,
            delta_micro: self.needed(self.delta, "composite delta")?,
            losses: self.needed(
                <[i64; SCENARIOS]>::try_from(self.losses.as_slice()).ok(),
                "16 scenario losses",
            )?,
        })
    }

    fn future(&mut self) -> Result<(), Refusal> {
        let expiry = self.needed(self.expiry, "expiry")?;
        let risk = self.risk()?;
        let held = (Contract::Future { expiry }, risk);
        self.drafted()?.contracts.push(held);
        Ok(())
    }

    fn option(&mut self) -> Result<(), Refusal> {
        let contract = Contract::Option {
            expiry: self.needed(self.expiry, "expiry")?,
            side: self.needed(self.side, "side")?,
            strike: self.needed(self.strike, "strike")?,
        };
        let risk = self.risk()?;
        self.drafted()?.contracts.push((contract, risk));
        Ok(())
    }
}

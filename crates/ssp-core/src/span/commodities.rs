use super::portfolios::{date, one, paise};
use super::refusal::{Refusal, not_modelled};
use super::table::Spread;
use super::tag::Tag;
use crate::spec::decimal::{scaled, whole};
use std::collections::BTreeMap;
use time::Date;

const FLAT: &str = "F";
const LEG_SIDES: [&str; 2] = ["A", "B"];
const VALUE_PLACES: usize = 6;

#[derive(Debug, Default)]
pub(super) struct Defined {
    pub(super) tiers: Vec<(Date, Date)>,
    pub(super) spreads: Vec<(i64, Spread)>,
    pub(super) short_option_minimum: bool,
}

#[derive(Debug, Default)]
struct DraftSpread {
    priority: Option<i64>,
    flat: bool,
    rate: Option<i64>,
    legs: Vec<(String, Date)>,
}

#[derive(Debug, Default)]
pub(super) struct Commodities {
    pub(super) found: BTreeMap<String, Defined>,
    symbol: String,
    defined: Defined,
    spread: DraftSpread,
    start: Option<Date>,
    end: Option<Date>,
    side: String,
    expiry: Option<Date>,
}

impl Commodities {
    pub(super) fn opened(&mut self, path: &[Tag]) {
        match path {
            [.., Tag::CcDef] => {
                self.symbol.clear();
                self.defined = Defined::default();
            }
            [.., Tag::CcDef, Tag::DSpread] => self.spread = DraftSpread::default(),
            [.., Tag::ScanTiers, Tag::Tier] => (self.start, self.end) = (None, None),
            [.., Tag::PLeg] => {
                self.side.clear();
                self.expiry = None;
            }
            _ => {}
        }
    }

    pub(super) fn closed(&mut self, path: &[Tag], text: &str) -> Result<(), Refusal> {
        match path {
            [.., Tag::CcDef, Tag::Cc] => self.symbol = text.to_string(),
            [.., Tag::CcDef, Tag::PfLink, Tag::PfCode] if text != self.symbol => {
                let found = "a portfolio of another name";
                return Err(not_modelled(found, &self.symbol, text, "its own"));
            }
            [.., Tag::CcDef, Tag::PfLink, Tag::Sc] => {
                one(text, "a portfolio's scaling factor", &self.symbol)?;
            }
            [.., Tag::CcDef, Tag::ScanTiers, Tag::Tier, Tag::SPe] => {
                self.start = Some(date(text, "a scan tier's start", &self.symbol)?);
            }
            [.., Tag::CcDef, Tag::ScanTiers, Tag::Tier, Tag::EPe] => {
                self.end = Some(date(text, "a scan tier's end", &self.symbol)?);
            }
            [.., Tag::CcDef, Tag::ScanTiers, Tag::Tier] => self.tier()?,
            [
                ..,
                Tag::CcDef,
                Tag::SomTiers,
                Tag::Tier,
                Tag::Rate,
                Tag::Val,
            ] => {
                self.short_option_minimum(text)?;
            }
            [.., Tag::CcDef, Tag::DSpread, part] => self.spread(&[*part], text)?,
            [.., Tag::CcDef, Tag::DSpread, group, part] => self.spread(&[*group, *part], text)?,
            [.., Tag::CcDef, Tag::DSpread] => self.end_spread()?,
            [.., Tag::CcDef] => self.define()?,
            _ => {}
        }
        Ok(())
    }

    fn needed<T>(&self, value: Option<T>, what: &'static str) -> Result<T, Refusal> {
        value.ok_or_else(|| Refusal::Incomplete(self.symbol.clone(), what))
    }

    fn tier(&mut self) -> Result<(), Refusal> {
        let start = self.needed(self.start, "start of a scan tier")?;
        let end = self.needed(self.end, "end of a scan tier")?;
        self.defined.tiers.push((start, end));
        Ok(())
    }

    fn short_option_minimum(&mut self, text: &str) -> Result<(), Refusal> {
        if scaled(text, VALUE_PLACES) != Ok(0) {
            let what = "the short option minimum";
            return Err(not_modelled(what, &self.symbol, text, "0"));
        }
        self.defined.short_option_minimum = true;
        Ok(())
    }

    fn spread(&mut self, inside: &[Tag], text: &str) -> Result<(), Refusal> {
        let symbol = &self.symbol;
        match inside {
            [Tag::Spread] => self.spread.priority = whole(text).ok(),
            [Tag::ChargeMeth] if text != FLAT => {
                return Err(not_modelled("a spread's method", symbol, text, "F"));
            }
            [Tag::ChargeMeth] => self.spread.flat = true,
            [Tag::Rate, Tag::Val] => {
                self.spread.rate = Some(paise(text, "a spread's rate", symbol)?);
            }
            [Tag::PLeg, Tag::Cc] if text != symbol => {
                let what = "a spread's other commodity";
                return Err(not_modelled(what, symbol, text, "none"));
            }
            [Tag::PLeg, Tag::Rs] => self.side = text.to_string(),
            [Tag::PLeg, Tag::I] => one(text, "a spread leg's ratio", symbol)?,
            [Tag::PLeg, Tag::Pe] => {
                self.expiry = Some(date(text, "a spread leg's expiry", symbol)?);
            }
            [Tag::PLeg] => {
                let expiry = self.needed(self.expiry, "expiry of a spread leg")?;
                let side = std::mem::take(&mut self.side);
                self.spread.legs.push((side, expiry));
            }
            _ => {}
        }
        Ok(())
    }

    fn end_spread(&mut self) -> Result<(), Refusal> {
        let spread = std::mem::take(&mut self.spread);
        let priority = self.needed(spread.priority, "priority of a spread")?;
        let rate = self.needed(spread.rate, "rate of a spread")?;
        self.needed(spread.flat.then_some(()), "method of a spread")?;
        let [(near_side, near), (far_side, far)] = spread.legs.as_slice() else {
            let legs = spread.legs.len().to_string();
            return Err(not_modelled("a spread's legs", &self.symbol, &legs, "2"));
        };
        let sides = [near_side.as_str(), far_side.as_str()];
        if sides != LEG_SIDES {
            let found = sides.join(" and ");
            return Err(not_modelled(
                "a spread's sides",
                &self.symbol,
                &found,
                "A and B",
            ));
        }
        let (near, far) = (*near, *far);
        self.defined
            .spreads
            .push((priority, Spread { near, far, rate }));
        Ok(())
    }

    fn define(&mut self) -> Result<(), Refusal> {
        if self.symbol.is_empty() {
            return Err(Refusal::Missing("combined commodity's code"));
        }
        let defined = std::mem::take(&mut self.defined);
        match self.found.insert(self.symbol.clone(), defined) {
            None => Ok(()),
            Some(_) => Err(Refusal::Twice(self.symbol.clone())),
        }
    }
}

use super::book::netted;
use super::files::{Clearing, InForce};
use super::position::Position;
use super::requirement::{Uncharged, elm, span_parts};
use super::unknown::Unknown;
use crate::exchange::Exchange;
use crate::span::table::Contract;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

const PAISE_OF_A_RUPEE: i64 = 100;
const STILL_OPEN: u64 = u64::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarginDay {
    pub date: Date,
    pub span: Option<i64>,
    pub elm: Option<i64>,
    pub premium: Option<i64>,
    pub m_t: Option<i64>,
    pub peak_second: Option<u64>,
    pub files: BTreeSet<String>,
    pub prior_eod: bool,
    pub excludes_delivery_margin: bool,
    pub unknown: BTreeSet<Unknown>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Moment {
    pub(super) second: u64,
    pub(super) span: Option<i64>,
    pub(super) elm: Option<i64>,
    pub(super) premium: Option<i64>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Hours {
    pub(super) open: u64,
    pub(super) close: u64,
}

pub(super) struct Stay<'a> {
    position: &'a Position,
    from: u64,
    until: u64,
}

pub(super) type Clearings = BTreeMap<Exchange, Clearing>;

pub(super) struct DayBook<'a> {
    date: Date,
    stays: Vec<Stay<'a>>,
    clearings: &'a Clearings,
    files: BTreeSet<String>,
    prior_eod: bool,
    unknown: BTreeSet<Unknown>,
}

impl Moment {
    pub(super) fn total(&self) -> Option<i64> {
        let blocked = self.span?.checked_add(self.elm?)?;
        blocked.checked_add(self.premium?)
    }
}

impl<'a> Stay<'a> {
    pub(super) fn of(position: &'a Position, date: Date, hours: Hours) -> Self {
        let from = match position.entry_date == date {
            true => position.entry_second,
            false => hours.open,
        };
        let until = match position.leaves_on(date) {
            Some(leaving) => leaving.second,
            None if position.expiry() == Some(date) => hours.close,
            None => STILL_OPEN,
        };
        Self {
            position,
            from,
            until,
        }
    }

    fn open_at(&self, second: u64) -> bool {
        self.from <= second && second < self.until
    }
}

pub(super) fn last_second(stays: &[Stay<'_>]) -> u64 {
    stays.iter().map(|stay| stay.until).max().unwrap_or(0)
}

fn spelled(underlying: &str, contract: &Contract) -> String {
    match contract {
        Contract::Future { expiry } => format!("{underlying} {expiry} FUT"),
        Contract::Option {
            expiry,
            side,
            strike,
        } => {
            let (rupees, paise) = (strike / PAISE_OF_A_RUPEE, strike % PAISE_OF_A_RUPEE);
            let side = side.name();
            match paise {
                0 => format!("{underlying} {expiry} {rupees} {side}"),
                paise => format!("{underlying} {expiry} {rupees}.{paise:02} {side}"),
            }
        }
    }
}

fn reason(uncharged: Uncharged, underlying: &str, file: &str) -> Unknown {
    match uncharged {
        Uncharged::Missing(contract) => Unknown::ContractMissing {
            contract: spelled(underlying, &contract),
            file: file.to_string(),
        },
        Uncharged::NoRate(contract) => Unknown::NoElm {
            contract: spelled(underlying, &contract),
        },
        Uncharged::TooLarge => Unknown::TooLarge {
            underlying: underlying.to_string(),
        },
    }
}

impl<'a> DayBook<'a> {
    pub(super) fn new(date: Date, stays: Vec<Stay<'a>>, clearings: &'a Clearings) -> Self {
        Self {
            date,
            stays,
            clearings,
            files: BTreeSet::new(),
            prior_eod: false,
            unknown: BTreeSet::new(),
        }
    }

    pub(super) fn seconds(&self) -> BTreeSet<u64> {
        let fills = self.stays.iter().flat_map(|stay| [stay.from, stay.until]);
        let files = self.clearings.values().flat_map(Clearing::seconds);
        let held = |second: &u64| self.stays.iter().any(|stay| stay.open_at(*second));
        fills
            .filter(|second| *second != STILL_OPEN)
            .chain(files.filter(held))
            .collect()
    }

    pub(super) fn moments(&mut self) -> Vec<Moment> {
        let seconds = self.seconds();
        seconds.into_iter().map(|second| self.at(second)).collect()
    }

    fn at(&mut self, second: u64) -> Moment {
        let mut books: BTreeMap<&'a str, Vec<&'a Position>> = BTreeMap::new();
        for stay in self.stays.iter().filter(|stay| stay.open_at(second)) {
            let held = books.entry(&stay.position.underlying).or_default();
            held.push(stay.position);
        }
        let (mut span, mut elm) = (Some(0i64), Some(0i64));
        for (underlying, held) in books {
            let charged = self.underlying(second, underlying, &held);
            span = span
                .zip(charged.0)
                .and_then(|(sum, of)| sum.checked_add(of));
            elm = elm.zip(charged.1).and_then(|(sum, of)| sum.checked_add(of));
        }
        Moment {
            second,
            span,
            elm,
            premium: self.premium(second),
        }
    }

    fn underlying(
        &mut self,
        second: u64,
        underlying: &str,
        held: &[&Position],
    ) -> (Option<i64>, Option<i64>) {
        match self.charged(second, underlying, held) {
            Ok(charged) => charged,
            Err(unknown) => {
                self.unknown.insert(unknown);
                (None, None)
            }
        }
    }

    fn in_force(
        &mut self,
        second: u64,
        position: &Position,
    ) -> Result<(&'a Clearing, &'a InForce), Unknown> {
        let clearings = self.clearings;
        let found = position
            .exchange()
            .and_then(|exchange| clearings.get(&exchange))
            .and_then(|clearing| Some((clearing, clearing.at(second)?)));
        let (clearing, file) = found.ok_or_else(|| Unknown::NoFile {
            underlying: position.underlying.clone(),
        })?;
        self.files.insert(file.name.clone());
        self.prior_eod |= file.prior;
        Ok((clearing, file))
    }

    fn charged(
        &mut self,
        second: u64,
        underlying: &str,
        held: &[&Position],
    ) -> Result<(Option<i64>, Option<i64>), Unknown> {
        let not_in_span = || Unknown::NotInSpan {
            symbol: underlying.to_string(),
        };
        let legs = held
            .iter()
            .map(|position| Some((position.contract?, position.quantity)))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(not_in_span)?;
        let book = netted(legs);
        let (Some(position), Some((first, _))) = (held.first(), book.first_key_value()) else {
            return Ok((Some(0), Some(0)));
        };
        let (clearing, file) = self.in_force(second, position)?;
        let reason = |uncharged| reason(uncharged, underlying, &file.name);
        let commodity = file.table()?.commodities.get(underlying);
        let commodity = commodity.ok_or_else(|| reason(Uncharged::Missing(*first)))?;
        let parts = span_parts(commodity, &book, self.date).map_err(reason)?;
        let span = parts.margin().ok_or_else(|| reason(Uncharged::TooLarge))?;
        self.files.extend(clearing.elm_files.iter().cloned());
        let exposure = match &clearing.elm {
            Err(unknown) => Err(unknown.clone()),
            Ok(rates) => elm(commodity, &book, |contract| {
                rates.rate_ppm(underlying, contract)
            })
            .map_err(reason),
        };
        match exposure {
            Ok(exposure) => Ok((Some(span), Some(exposure))),
            Err(unknown) => {
                self.unknown.insert(unknown);
                Ok((Some(span), None))
            }
        }
    }

    fn premium(&mut self, second: u64) -> Option<i64> {
        let mut payable = 0i128;
        for stay in self.stays.iter().filter(|stay| stay.position.is_option()) {
            let position = stay.position;
            let quantity = i128::from(position.quantity);
            if position.entry_date == self.date && position.entry_second <= second {
                payable += quantity * i128::from(position.entry_price);
            }
            let sold = position
                .leaves_on(self.date)
                .filter(|leaving| leaving.second <= second && !leaving.settled);
            let Some(leaving) = sold else {
                continue;
            };
            let Some(price) = leaving.price else {
                self.unknown.insert(Unknown::NoPrice {
                    trade: position.trade,
                });
                return None;
            };
            payable -= quantity * i128::from(price);
        }
        i64::try_from(payable.max(0)).ok()
    }

    pub(super) fn finish(mut self, excludes_delivery_margin: bool) -> MarginDay {
        let moments = self.moments();
        let peak = moments.iter().rev().max_by_key(|moment| moment.total());
        let known = self.unknown.is_empty() && moments.iter().all(|m| m.total().is_some());
        let peak = peak.filter(|_| known);
        let highest = |pick: fn(&Moment) -> Option<i64>| {
            moments
                .iter()
                .map(pick)
                .try_fold(None, |most: Option<i64>, amount| {
                    Some(most.max(Some(amount?)))
                })
                .flatten()
        };
        let column = |pick: fn(&Moment) -> Option<i64>| peak.map_or_else(|| highest(pick), pick);
        MarginDay {
            date: self.date,
            span: column(|moment| moment.span),
            elm: column(|moment| moment.elm),
            premium: column(|moment| moment.premium),
            m_t: peak.and_then(Moment::total),
            peak_second: peak.map(|moment| moment.second),
            files: self.files,
            prior_eod: self.prior_eod,
            excludes_delivery_margin,
            unknown: self.unknown,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/moments.rs"]
mod moments;

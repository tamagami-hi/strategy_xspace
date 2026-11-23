use super::book::Book;
use crate::costs::units::ceil_div;
use crate::span::elm::ONE_PPM;
use crate::span::table::{Commodity, Contract, Risk, SCENARIOS, Spread};
use std::collections::BTreeMap;
use time::Date;

const ONE_MICRO: i128 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uncharged {
    Missing(Contract),
    NoRate(Contract),
    TooLarge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanParts {
    pub scan: i64,
    pub calendar: i64,
    pub nov: i64,
}

impl SpanParts {
    pub fn margin(&self) -> Option<i64> {
        let risk = self.scan.checked_add(self.calendar)?;
        Some(risk.checked_sub(self.nov)?.max(0))
    }
}

type Held<'a> = (Contract, i128, &'a Risk);

pub fn span_parts(commodity: &Commodity, book: &Book, day: Date) -> Result<SpanParts, Uncharged> {
    let held = book
        .iter()
        .map(|(contract, quantity)| {
            let risk = commodity
                .risk(contract)
                .ok_or(Uncharged::Missing(*contract))?;
            Ok((*contract, i128::from(*quantity), risk))
        })
        .collect::<Result<Vec<Held<'_>>, Uncharged>>()?;
    let (expiring, rest): (Vec<Held<'_>>, Vec<Held<'_>>) = held
        .iter()
        .copied()
        .partition(|(contract, ..)| contract.expiry() == day);
    Ok(SpanParts {
        scan: paise(scan(&expiring) + scan(&rest))?,
        calendar: paise(calendar(&commodity.spreads, &rest))?,
        nov: paise(net_option_value(&held))?,
    })
}

pub fn elm(
    commodity: &Commodity,
    book: &Book,
    rate_ppm: impl Fn(&Contract) -> Option<i64>,
) -> Result<i64, Uncharged> {
    let mut charged = 0i128;
    for (contract, quantity) in book {
        let price = match contract {
            Contract::Option { .. } if *quantity > 0 => continue,
            Contract::Option { .. } => commodity.price,
            Contract::Future { .. } => {
                let risk = commodity.risk(contract);
                risk.ok_or(Uncharged::Missing(*contract))?.price
            }
        };
        let rate = rate_ppm(contract).ok_or(Uncharged::NoRate(*contract))?;
        charged += i128::from(quantity.unsigned_abs()) * i128::from(price) * i128::from(rate);
    }
    paise(ceil_div(charged, ONE_PPM))
}

fn paise(amount: i128) -> Result<i64, Uncharged> {
    i64::try_from(amount).map_err(|_| Uncharged::TooLarge)
}

fn scan(held: &[Held<'_>]) -> i128 {
    let loss = |scenario: usize| -> i128 {
        held.iter()
            .map(|(_, quantity, risk)| quantity * i128::from(risk.losses[scenario]))
            .sum()
    };
    (0..SCENARIOS).map(loss).fold(0, i128::max)
}

fn net_option_value(held: &[Held<'_>]) -> i128 {
    held.iter()
        .filter(|(contract, ..)| contract.is_option())
        .map(|(_, quantity, risk)| quantity * i128::from(risk.price))
        .sum()
}

fn calendar(spreads: &[Spread], held: &[Held<'_>]) -> i128 {
    let mut deltas: BTreeMap<Date, i128> = BTreeMap::new();
    for (contract, quantity, risk) in held {
        *deltas.entry(contract.expiry()).or_default() += quantity * i128::from(risk.delta_micro);
    }
    let mut charged = 0;
    for spread in spreads {
        let delta = |expiry: Date| deltas.get(&expiry).copied().unwrap_or(0);
        let (near, far) = (delta(spread.near), delta(spread.far));
        if near.signum() * far.signum() >= 0 {
            continue;
        }
        let matched = near.abs().min(far.abs());
        charged += matched * i128::from(spread.rate);
        deltas.insert(spread.near, near - near.signum() * matched);
        deltas.insert(spread.far, far - far.signum() * matched);
    }
    ceil_div(charged, ONE_MICRO)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/arithmetic.rs"]
mod arithmetic;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/expiry.rs"]
mod expiry;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/marginism.rs"]
mod marginism;

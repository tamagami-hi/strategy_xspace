use super::by_name;
use crate::exchange::Exchange;
use crate::results::settings::iso_date;
use crate::tables::{
    ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind, charge_in_force,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChargeStandIn {
    pub row: i64,
    #[serde(with = "by_name")]
    pub exchange: Exchange,
    #[serde(with = "by_name")]
    pub instrument_kind: InstrumentKind,
    #[serde(with = "by_name")]
    pub component: ChargeComponent,
    #[serde(with = "by_name")]
    pub side: ChargeSide,
    #[serde(with = "by_name")]
    pub basis: ChargeBasis,
    pub rate_ppb: i64,
    #[serde(with = "iso_date")]
    pub effective_from: Date,
    #[serde(with = "iso_date")]
    pub from: Date,
    #[serde(with = "iso_date")]
    pub to: Date,
}

impl ChargeStandIn {
    pub fn of(row: &ChargeRow, days: impl Iterator<Item = Date> + Clone) -> Option<Self> {
        let served = days.filter(|day| *day < row.effective_from);
        Some(Self {
            row: row.id,
            exchange: row.exchange,
            instrument_kind: row.instrument_kind,
            component: row.component,
            side: row.side,
            basis: row.basis,
            rate_ppb: row.rate_ppb,
            effective_from: row.effective_from,
            from: served.clone().min()?,
            to: served.max()?,
        })
    }
}

impl ChargeStandIn {
    pub(super) fn is_of(&self, row: &ChargeRow) -> bool {
        let settles = |basis| basis == ChargeBasis::SettlementValue;
        let own = (self.exchange, self.instrument_kind, self.component);
        own == (row.exchange, row.instrument_kind, row.component)
            && settles(self.basis) == settles(row.basis)
            && (self.side == row.side || overlaps(self.side, row.side))
    }
}

fn overlaps(one: ChargeSide, other: ChargeSide) -> bool {
    one != other && (one == ChargeSide::Both || other == ChargeSide::Both)
}

fn nearest_charge(held: &[ChargeRow], side: ChargeSide, date: Date) -> Option<&ChargeRow> {
    if held.iter().any(|row| overlaps(row.side, side)) {
        return None;
    }
    let own = || held.iter().filter(|row| row.side == side);
    let first = own().map(|row| row.effective_from).min()?;
    let mut earliest = own().filter(|row| row.effective_from == first);
    let row = earliest.next()?;
    (date < first && earliest.next().is_none()).then_some(row)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BareCharge {
    pub component: ChargeComponent,
    pub side: ChargeSide,
    pub settles: bool,
}

impl BareCharge {
    fn of(row: &ChargeRow) -> Self {
        Self {
            component: row.component,
            side: row.side,
            settles: row.basis == ChargeBasis::SettlementValue,
        }
    }
}

pub fn charges_from(
    rows: &[ChargeRow],
    (exchange, kind): (Exchange, InstrumentKind),
) -> Option<Date> {
    let mut first: BTreeMap<BareCharge, Date> = BTreeMap::new();
    let own = rows
        .iter()
        .filter(|row| row.exchange == exchange && row.instrument_kind == kind);
    for row in own {
        let from = first
            .entry(BareCharge::of(row))
            .or_insert(row.effective_from);
        *from = row.effective_from.min(*from);
    }
    first.into_values().max()
}

pub fn stood_in_charges(
    rows: &[ChargeRow],
    (exchange, kind): (Exchange, InstrumentKind),
    date: Date,
    days: impl Iterator<Item = Date> + Clone,
) -> (Vec<ChargeStandIn>, Vec<BareCharge>) {
    let of_kind = |row: &&ChargeRow| row.exchange == exchange && row.instrument_kind == kind;
    let own: Vec<&ChargeRow> = rows.iter().filter(of_kind).collect();
    let levied: BTreeSet<BareCharge> = own.iter().map(|row| BareCharge::of(row)).collect();
    let (mut stood, mut bare) = (Vec::new(), Vec::new());
    for charge in levied {
        let alike = |row: &&&ChargeRow| {
            let other = BareCharge::of(row);
            (other.component, other.settles) == (charge.component, charge.settles)
        };
        let held: Vec<ChargeRow> = own.iter().filter(alike).copied().cloned().collect();
        let BareCharge {
            component, side, ..
        } = charge;
        if charge_in_force(&held, exchange, kind, component, side, date).is_some() {
            continue;
        }
        match nearest_charge(&held, side, date) {
            Some(row) => stood.extend(ChargeStandIn::of(row, days.clone())),
            None => bare.push(charge),
        }
    }
    (stood, bare)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/stand_ins/charges.rs"]
mod tests;

use super::document::{Document, Instrument, StrategyType, Underlying};
use super::holding::dte_weekends;
use super::issue::{Code, Issue, Pointer};
use crate::catalogue::object::{Catalogue, Reason, UnderlyingEntry};
use crate::stand_ins::StandIns;
use crate::tables::InstrumentKind;
use std::collections::BTreeSet;

pub const INDEX: &str = "index";
pub const STOCK: &str = "stock";
pub const OPTIONS: &str = "options";
pub const FUTURES: &str = "futures";
pub const EQUITY: &str = "equity";

fn kind_and_name(document: &Document) -> (&'static str, &str, &'static str) {
    match &document.underlying {
        Underlying::Index { name } => (INDEX, name, "name"),
        Underlying::Stock { symbol } => (STOCK, symbol, "symbol"),
    }
}

pub fn listed<'c>(document: &Document, catalogue: &'c Catalogue) -> Option<&'c UnderlyingEntry> {
    let (kind, name, _) = kind_and_name(document);
    catalogue
        .underlyings
        .iter()
        .find(|entry| entry.kind == kind && entry.name == name)
}

pub fn traded(document: &Document) -> BTreeSet<&'static str> {
    document
        .every_leg()
        .map(|leg| match leg.instrument {
            Instrument::Option { .. } => OPTIONS,
            Instrument::Future { .. } => FUTURES,
            Instrument::Equity => EQUITY,
        })
        .collect()
}

fn stands_aside(document: &Document, reason: &Reason) -> bool {
    let delivery = InstrumentKind::EquityDelivery.name();
    document.strategy_type == StrategyType::Intraday
        && reason
            .fields
            .get("kind")
            .is_some_and(|kind| kind == delivery)
}

pub fn reasons(document: &Document, entry: &UnderlyingEntry) -> Vec<Reason> {
    let mut found: Vec<Reason> = Vec::new();
    for instrument in traded(document) {
        let listed = entry
            .instruments
            .iter()
            .find(|listed| listed.instrument == instrument);
        let held = match listed {
            Some(listed) => listed.reasons.clone().unwrap_or_default(),
            None => entry.reasons.clone(),
        };
        for reason in held {
            if !found.contains(&reason) && !stands_aside(document, &reason) {
                found.push(reason);
            }
        }
    }
    found
}

fn future_slots(document: &Document) -> Vec<usize> {
    let slots = document.every_leg().filter_map(|leg| match leg.instrument {
        Instrument::Future { slot } => slot.leg().future_slot(),
        Instrument::Option { .. } | Instrument::Equity => None,
    });
    slots.collect()
}

pub fn stand_ins(document: &Document, entry: &UnderlyingEntry) -> StandIns {
    let mut found = StandIns::default();
    let traded = traded(document);
    let own = entry.instruments.iter();
    for listed in own.filter(|listed| traded.contains(listed.instrument)) {
        let mut own = listed.stand_ins.clone();
        if let Some(bare) = listed
            .bare_lots
            .as_ref()
            .filter(|_| listed.instrument == FUTURES)
        {
            let held = bare.in_slots(&future_slots(document));
            (own.lot_sizes, own.no_lot) = held.stood_in(&entry.splits);
        }
        found.join(own);
    }
    if document.strategy_type == StrategyType::Intraday {
        let delivery = InstrumentKind::EquityDelivery;
        found
            .charges
            .retain(|charge| charge.instrument_kind != delivery);
    }
    found
}

pub fn check_underlying(document: &Document, catalogue: &Catalogue) -> Vec<Issue> {
    let (kind, name, key) = kind_and_name(document);
    let path = Pointer::root().key("underlying");
    let Some(entry) = listed(document, catalogue) else {
        let message = format!("the archive holds no {kind} named {name}");
        return vec![Issue::new(Code::Underlying, &path.key(key), message)];
    };
    let mut issues = dte_weekends(document, name, &entry.option_expiries);
    let held = reasons(document, entry);
    if held.is_empty() {
        return issues;
    }
    let named: Vec<String> = held
        .iter()
        .map(|reason| format!("{}: {}", reason.code, reason.message))
        .collect();
    let message = format!("{name} cannot be backtested: {}", named.join("; "));
    issues.push(Issue::new(Code::NotBacktestable, &path, message));
    issues
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/underlying.rs"]
mod tests;

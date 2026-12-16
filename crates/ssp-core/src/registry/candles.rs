use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Skip};
use crate::registry::candle_keys::{LeftOut, StockEvidence, assign, candle_keys};
use crate::registry::error::RegistryError;
use crate::registry::record::Batch;
use crate::registry::register::Assigner;
use crate::registry::writer::RegistryWriter;
use crate::scan::candles::{LeftOutSource, candle_source, list_candle_sources};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedCandleDay {
    pub place: Place,
    pub error: CandleFileError,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandleRegistration {
    pub root_found: bool,
    pub dates: u64,
    pub source_days: u64,
    pub new_keys: u64,
    pub already_registered: u64,
    pub registered: Vec<Place>,
    pub refused: Vec<RefusedCandleDay>,
    pub left_out: BTreeMap<String, LeftOutSource>,
    pub skipped: BTreeMap<Skip, u64>,
    pub unreadable: Vec<PathBuf>,
}

impl CandleRegistration {
    fn leave_out(&mut self, place: &Place, reason: LeftOut) {
        if let LeftOut::Refused(error) = reason {
            let place = place.clone();
            self.refused.push(RefusedCandleDay { place, error });
            return;
        }
        let date = place.date;
        let source = self.left_out.entry(candle_source(place));
        let left = source.or_insert_with(|| LeftOutSource {
            reason: reason.to_string(),
            days: 0,
            first: date,
            last: date,
        });
        left.days += 1;
        left.first = left.first.min(date);
        left.last = left.last.max(date);
    }
}

pub fn register_candles(
    root: &Path,
    writer: &mut RegistryWriter,
) -> Result<CandleRegistration, RegistryError> {
    let mut registration = CandleRegistration::default();
    if !root.is_dir() {
        return Ok(registration);
    }
    registration.root_found = true;
    let listing = list_candle_sources(root);
    let mut stocks = StockEvidence::new(root);
    for places in listing.by_date.values() {
        let mut added: Vec<(Batch, &Place)> = Vec::new();
        let registry = writer.registry();
        let mut assigner = Assigner::new(registry);
        for place in places {
            if registry.is_registered(place.date, &candle_source(place)) {
                registration.already_registered += 1;
                continue;
            }
            match candle_keys(root, place, &mut stocks) {
                Ok((keys, day)) => added.push((assign(keys, day, &mut assigner), place)),
                Err(reason) => registration.leave_out(place, reason),
            }
        }
        if added.is_empty() {
            continue;
        }
        let (batches, places): (Vec<Batch>, Vec<&Place>) = added.into_iter().unzip();
        writer.append(&batches)?;
        registration.dates += 1;
        registration.source_days += batches.len() as u64;
        registration.new_keys += batches.iter().map(|b| b.keys.len() as u64).sum::<u64>();
        registration.registered.extend(places.into_iter().cloned());
    }
    registration.skipped = listing.skipped;
    registration.unreadable = listing.unreadable;
    Ok(registration)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/candles.rs"]
mod tests;

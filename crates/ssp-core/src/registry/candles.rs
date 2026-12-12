use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, Skip, Timeframe};
use crate::exchange::Exchange;
use crate::registry::candle_keys::{LeftOut, StockEvidence, assign, candle_keys, candle_source};
use crate::registry::error::RegistryError;
use crate::registry::record::Batch;
use crate::registry::register::Assigner;
use crate::registry::writer::RegistryWriter;
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedCandleDay {
    pub place: Place,
    pub error: CandleFileError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOutSource {
    pub reason: String,
    pub days: u64,
    pub first: Date,
    pub last: Date,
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandleListing {
    pub by_date: BTreeMap<Date, Vec<Place>>,
    pub skipped: BTreeMap<Skip, u64>,
    pub unreadable: Vec<PathBuf>,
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

pub fn list_candle_sources(root: &Path) -> CandleListing {
    let mut lister = Lister {
        root,
        listing: CandleListing::default(),
    };
    let mut timeframes: Vec<(Timeframe, String)> = lister
        .entries(Path::new(""))
        .into_iter()
        .filter(|(_, is_folder)| *is_folder)
        .filter_map(|(name, _)| Timeframe::from_folder(&name).map(|found| (found, name)))
        .collect();
    timeframes.sort();
    for (_, timeframe) in timeframes {
        for segment in Segment::ALL {
            for exchange in Exchange::ALL {
                let base = Path::new(&timeframe)
                    .join(segment.folder())
                    .join(exchange.name());
                lister.list_segment(&base, segment.has_group());
            }
        }
    }
    let mut listing = lister.listing;
    for places in listing.by_date.values_mut() {
        places.sort();
    }
    listing
}

struct Lister<'r> {
    root: &'r Path,
    listing: CandleListing,
}

impl Lister<'_> {
    fn list_segment(&mut self, base: &Path, grouped: bool) {
        let groups = match grouped {
            false => vec![base.to_path_buf()],
            true => {
                let mut groups = Vec::new();
                for (name, is_folder) in self.entries(base) {
                    match is_folder {
                        true => groups.push(base.join(name)),
                        false => self.skip(Skip::Misnamed),
                    }
                }
                groups
            }
        };
        for group in groups {
            for (year, is_folder) in self.entries(&group) {
                if !is_folder {
                    self.skip(Skip::Misnamed);
                    continue;
                }
                let folder = group.join(year);
                for (file, is_folder) in self.entries(&folder) {
                    let relative = folder.join(file);
                    match (is_folder, Place::of_relative(&relative)) {
                        (false, Ok(place)) => {
                            let days = self.listing.by_date.entry(place.date).or_default();
                            days.push(place);
                        }
                        (false, Err(skip)) => self.skip(skip),
                        (true, _) => self.skip(Skip::Misnamed),
                    }
                }
            }
        }
    }

    fn skip(&mut self, skip: Skip) {
        *self.listing.skipped.entry(skip).or_default() += 1;
    }

    fn entries(&mut self, folder: &Path) -> Vec<(String, bool)> {
        let listed = fs::read_dir(self.root.join(folder)).and_then(|listing| {
            listing
                .map(|entry| {
                    let entry = entry?;
                    let is_folder = entry.file_type()?.is_dir();
                    Ok((entry.file_name().to_string_lossy().into_owned(), is_folder))
                })
                .collect::<std::io::Result<Vec<_>>>()
        });
        match listed {
            Ok(mut found) => {
                found.sort();
                found
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(_) => {
                self.listing.unreadable.push(folder.to_path_buf());
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/candles.rs"]
mod tests;

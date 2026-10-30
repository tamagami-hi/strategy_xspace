use crate::archive::chain::axes::{DayAxes, scan_day_axes};
use crate::archive::chain::columns::Side;
use crate::archive::chain::scan::{DayScan, SegmentScan};
use crate::archive::error::DayError;
use crate::archive::layout::{INDICES, Ignored, Underlying, list_chain_days};
use crate::exchange::Exchange;
use crate::registry::error::RegistryError;
use crate::registry::key::{Index, Key};
use crate::registry::record::{Batch, DayRecord, KeyRecord, SegmentRecord};
use crate::registry::table::Registry;
use crate::registry::writer::RegistryWriter;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use time::Date;

const SIDES: [Side; 2] = [Side::Call, Side::Put];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedDay {
    pub underlying: Underlying,
    pub date: Date,
    pub error: DayError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceDay {
    pub underlying: Underlying,
    pub date: Date,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registration {
    pub indices_found: bool,
    pub dates: u64,
    pub source_days: u64,
    pub new_keys: u64,
    pub already_registered: u64,
    pub registered: Vec<SourceDay>,
    pub refused: Vec<RefusedDay>,
    pub unclassified: Vec<SourceDay>,
    pub ignored: Vec<Ignored>,
}

pub fn source_of(underlying: Underlying) -> String {
    format!("{INDICES}/{}", underlying.name())
}

pub fn underlying_of(source: &str) -> Option<Underlying> {
    let name = source.strip_prefix(INDICES)?.strip_prefix('/')?;
    Underlying::from_name(name)
}

pub fn register_index_chains(
    archive: &Path,
    writer: &mut RegistryWriter,
) -> Result<Registration, RegistryError> {
    let mut registration = Registration::default();
    let indices = archive.join(INDICES);
    if !indices.is_dir() {
        return Ok(registration);
    }
    registration.indices_found = true;
    let listing = list_chain_days(archive, None).map_err(|error| {
        RegistryError::Io(format!("could not list {}: {error}", indices.display()))
    })?;
    let mut days = listing.days;
    days.sort_by_key(|day| (day.date, day.underlying));
    for sources in days.chunk_by(|a, b| a.date == b.date) {
        let mut registry = writer.registry().clone();
        let mut batches = Vec::new();
        let mut added = Vec::new();
        for files in sources {
            if registry.is_registered(files.date, &source_of(files.underlying)) {
                registration.already_registered += 1;
                continue;
            }
            let Some(index) = Index::classified(files.underlying) else {
                registration.unclassified.push(SourceDay {
                    underlying: files.underlying,
                    date: files.date,
                });
                continue;
            };
            match derive(&scan_day_axes(files), index.exchange, &registry) {
                Ok(batch) => {
                    registry.apply_batch(&batch).map_err(RegistryError::Batch)?;
                    registration.new_keys += batch.keys.len() as u64;
                    batches.push(batch);
                    added.push(SourceDay {
                        underlying: files.underlying,
                        date: files.date,
                    });
                }
                Err(error) => registration.refused.push(RefusedDay {
                    underlying: files.underlying,
                    date: files.date,
                    error,
                }),
            }
        }
        if !batches.is_empty() {
            writer.append(&batches)?;
            registration.registered.extend(added);
            registration.dates += 1;
            registration.source_days += batches.len() as u64;
        }
    }
    registration.ignored = listing.ignored;
    Ok(registration)
}

pub fn derive(day: &DayAxes, exchange: Exchange, registry: &Registry) -> Result<Batch, DayError> {
    let scan = day.scan();
    if let Some(error) = &scan.error {
        return Err(error.clone());
    }
    let header = scan
        .header()
        .expect("a day the scan does not refuse has its header");
    let index = Index {
        underlying: scan.underlying,
        exchange,
    };
    let mut assigner = Assigner {
        registry,
        added: Vec::new(),
        pending: HashMap::new(),
    };
    let mut ids = BTreeSet::new();
    let mut previous: Option<&[i64]> = None;
    for axis in day.kept_axes() {
        if previous == Some(axis) {
            continue;
        }
        previous = Some(axis);
        ids.insert(assigner.id_of(Key::IndexSpot(index)));
        ids.insert(assigner.id_of(Key::IndiaVix));
        for &strike_paise in axis {
            for side in SIDES {
                ids.insert(assigner.id_of(Key::IndexOption {
                    index,
                    expiry: header.expiry_date,
                    strike_paise,
                    side,
                }));
            }
        }
    }
    Ok(Batch {
        keys: assigner.added,
        attributes: Vec::new(),
        day: day_record(scan, ids),
    })
}

struct Assigner<'a> {
    registry: &'a Registry,
    added: Vec<KeyRecord>,
    pending: HashMap<Key, u32>,
}

impl Assigner<'_> {
    fn id_of(&mut self, key: Key) -> u32 {
        if let Some(id) = self
            .registry
            .id(&key)
            .or_else(|| self.pending.get(&key).copied())
        {
            return id;
        }
        let id = self.registry.assigned() + self.added.len() as u32 + 1;
        self.pending.insert(key.clone(), id);
        self.added.push(KeyRecord { id, key });
        id
    }
}

fn day_record(scan: &DayScan, ids: BTreeSet<u32>) -> DayRecord {
    DayRecord {
        date: scan.date,
        source: source_of(scan.underlying),
        segments: scan.segments.iter().map(segment_record).collect(),
        expiry_date: scan.expiry_date(),
        frames: scan.kept.len() as u64,
        duplicates: scan.duplicates,
        refused: scan.refused_frames(),
        axis_untrusted: scan.axis_untrusted(),
        ids: ids.into_iter().collect(),
    }
}

fn segment_record(segment: &SegmentScan) -> SegmentRecord {
    let header = segment
        .header
        .as_ref()
        .expect("a segment of a day the scan does not refuse has its header");
    let name = segment
        .relative
        .rsplit_once('/')
        .map_or(segment.relative.as_str(), |(_, name)| name);
    SegmentRecord {
        name: name.to_string(),
        schema_version: header.schema_version,
        frames: segment.valid_frames(),
        tickvault_rate: header.tickvault_rate,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/register.rs"]
mod tests;

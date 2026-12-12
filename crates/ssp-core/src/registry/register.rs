use crate::archive::chain::axes::{DayAxes, scan_day_axes};
use crate::archive::chain::columns::Side;
use crate::archive::chain::scan::{DayScan, SegmentScan};
use crate::archive::error::DayError;
use crate::archive::layout::{
    ChainDayFiles, INDICES, Ignored, MatrixDayFiles, MatrixKind, Underlying, list_chain_days,
    list_matrix_days,
};
use crate::archive::matrix::scan::scan_matrix_day;
use crate::exchange::Exchange;
use crate::registry::error::RegistryError;
use crate::registry::key::{Index, Key};
use crate::registry::matrix::{
    MatrixDerived, MatrixSourceDay, RefusedMatrixDay, UnclassifiedMatrixDay, derive_matrix,
};
use crate::registry::record::{Batch, DayRecord, KeyRecord, SegmentRecord};
use crate::registry::table::Registry;
use crate::registry::writer::RegistryWriter;
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
    pub matrix_registered: Vec<MatrixSourceDay>,
    pub matrix_refused: Vec<RefusedMatrixDay>,
    pub matrix_unclassified: Vec<UnclassifiedMatrixDay>,
    pub ignored: Vec<Ignored>,
}

enum SourceFiles {
    Chain(ChainDayFiles),
    Matrix(MatrixDayFiles),
}

enum Added {
    Chain(SourceDay),
    Matrix(MatrixSourceDay),
}

pub fn source_of(underlying: Underlying) -> String {
    format!("{INDICES}/{}", underlying.name())
}

pub fn underlying_of(source: &str) -> Option<Underlying> {
    let name = source.strip_prefix(INDICES)?.strip_prefix('/')?;
    Underlying::from_name(name)
}

pub(crate) fn file_name(relative: &str) -> &str {
    relative.rsplit_once('/').map_or(relative, |(_, name)| name)
}

pub fn register_archive(
    archive: &Path,
    writer: &mut RegistryWriter,
) -> Result<Registration, RegistryError> {
    let mut registration = Registration::default();
    if !archive.join(INDICES).is_dir() {
        return Ok(registration);
    }
    registration.indices_found = true;
    let (by_date, ignored) = list_sources(archive)?;
    for sources in by_date.values() {
        let mut registry = writer.registry().clone();
        let mut batches = Vec::new();
        let mut added = Vec::new();
        for source in sources {
            if let Some((batch, day)) = register_source(source, &registry, &mut registration) {
                registry.apply_batch(&batch).map_err(RegistryError::Batch)?;
                registration.new_keys += batch.keys.len() as u64;
                batches.push(batch);
                added.push(day);
            }
        }
        if !batches.is_empty() {
            writer.append(&batches)?;
            registration.dates += 1;
            registration.source_days += batches.len() as u64;
            for day in added {
                match day {
                    Added::Chain(day) => registration.registered.push(day),
                    Added::Matrix(day) => registration.matrix_registered.push(day),
                }
            }
        }
    }
    registration.ignored = ignored;
    Ok(registration)
}

type Listed = (BTreeMap<Date, Vec<SourceFiles>>, Vec<Ignored>);

fn list_sources(archive: &Path) -> Result<Listed, RegistryError> {
    let listed = |folder: &str, error: std::io::Error| {
        let path = archive.join(folder);
        RegistryError::Io(format!("could not list {}: {error}", path.display()))
    };
    let listing = list_chain_days(archive, None).map_err(|error| listed(INDICES, error))?;
    let mut chains = listing.days;
    chains.sort_by_key(|day| (day.date, day.underlying));
    let mut by_date: BTreeMap<Date, Vec<SourceFiles>> = BTreeMap::new();
    for files in chains {
        by_date
            .entry(files.date)
            .or_default()
            .push(SourceFiles::Chain(files));
    }
    let mut ignored = listing.ignored;
    for kind in MatrixKind::ALL {
        if !archive.join(kind.folder()).is_dir() {
            continue;
        }
        let matrices =
            list_matrix_days(archive, kind).map_err(|error| listed(kind.folder(), error))?;
        for files in matrices.days {
            by_date
                .entry(files.date)
                .or_default()
                .push(SourceFiles::Matrix(files));
        }
        ignored.extend(matrices.ignored);
    }
    ignored.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok((by_date, ignored))
}

fn register_source(
    source: &SourceFiles,
    registry: &Registry,
    registration: &mut Registration,
) -> Option<(Batch, Added)> {
    match source {
        SourceFiles::Chain(files) => {
            let day = SourceDay {
                underlying: files.underlying,
                date: files.date,
            };
            if registry.is_registered(files.date, &source_of(files.underlying)) {
                registration.already_registered += 1;
                return None;
            }
            let Some(index) = Index::classified(files.underlying) else {
                registration.unclassified.push(day);
                return None;
            };
            match derive(&scan_day_axes(files), index.exchange, registry) {
                Ok(batch) => Some((batch, Added::Chain(day))),
                Err(error) => {
                    registration.refused.push(RefusedDay {
                        underlying: files.underlying,
                        date: files.date,
                        error,
                    });
                    None
                }
            }
        }
        SourceFiles::Matrix(files) => {
            let (kind, date) = (files.kind, files.date);
            if registry.is_registered(date, kind.folder()) {
                registration.already_registered += 1;
                return None;
            }
            match derive_matrix(&scan_matrix_day(files), registry) {
                Ok(MatrixDerived::Batch(batch)) => {
                    Some((batch, Added::Matrix(MatrixSourceDay { kind, date })))
                }
                Ok(MatrixDerived::Unclassified(underlyings)) => {
                    let day = UnclassifiedMatrixDay {
                        kind,
                        date,
                        underlyings,
                    };
                    registration.matrix_unclassified.push(day);
                    None
                }
                Err(error) => {
                    let day = RefusedMatrixDay { kind, date, error };
                    registration.matrix_refused.push(day);
                    None
                }
            }
        }
    }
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
    let mut assigner = Assigner::new(registry);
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
        keys: assigner.added(),
        attributes: Vec::new(),
        day: day_record(scan, ids),
    })
}

pub(crate) struct Assigner<'a> {
    registry: &'a Registry,
    added: Vec<KeyRecord>,
    pending: HashMap<Key, u32>,
}

impl<'a> Assigner<'a> {
    pub(crate) fn new(registry: &'a Registry) -> Self {
        Self {
            registry,
            added: Vec::new(),
            pending: HashMap::new(),
        }
    }

    pub(crate) fn id_of(&mut self, key: Key) -> u32 {
        if let Some(id) = self
            .registry
            .id(&key)
            .or_else(|| self.pending.get(&key).copied())
        {
            return id;
        }
        let id = self.registry.assigned() + self.pending.len() as u32 + 1;
        self.pending.insert(key.clone(), id);
        self.added.push(KeyRecord { id, key });
        id
    }

    pub(crate) fn added(self) -> Vec<KeyRecord> {
        self.added
    }

    pub(crate) fn take_added(&mut self) -> Vec<KeyRecord> {
        std::mem::take(&mut self.added)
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
    SegmentRecord {
        name: file_name(&segment.relative).to_string(),
        schema_version: header.schema_version,
        frames: segment.valid_frames(),
        tickvault_rate: header.tickvault_rate,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/register.rs"]
mod tests;

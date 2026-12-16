use crate::archive::chain::axes::scan_day_axes;
use crate::archive::layout::{MatrixKind, Underlying, chain_day_files, matrix_day_files};
use crate::archive::matrix::scan::scan_matrix_day;
use crate::registry::candle_keys::{StockEvidence, derive_candle};
use crate::registry::key::Index;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::matrix::{MatrixDerived, derive_matrix};
use crate::registry::record::{Batch, DayRecord};
use crate::registry::register::{derive, underlying_of};
use crate::registry::table::Registry;
use crate::registry::withdrawn::read_withdrawn;
use crate::scan::candles::{is_candle_source, place_of};
use std::fmt::Debug;
use std::fs;
use std::path::Path;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub date: Option<Date>,
    pub source: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rebuild {
    pub source_days: u64,
    pub keys: u64,
    pub withdrawn: u64,
    pub difference: Option<Difference>,
}

impl Rebuild {
    pub fn reproduced(&self) -> bool {
        self.difference.is_none()
    }

    fn stop(mut self, date: Option<Date>, source: Option<String>, detail: String) -> Self {
        self.difference = Some(Difference {
            date,
            source,
            detail,
        });
        self
    }
}

pub fn rebuild_check(archive: &Path, folder: &Path) -> Rebuild {
    rebuild_check_with(archive, None, folder)
}

pub fn rebuild_check_with(archive: &Path, candles: Option<&Path>, folder: &Path) -> Rebuild {
    let rebuild = Rebuild {
        source_days: 0,
        keys: 0,
        withdrawn: 0,
        difference: None,
    };
    let path = folder.join(LOG_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            let detail = format!("the log {} could not be read: {error}", path.display());
            return rebuild.stop(None, None, detail);
        }
    };
    let withdrawn = match read_withdrawn(folder) {
        Ok(withdrawn) => withdrawn,
        Err(detail) => return rebuild.stop(None, None, detail),
    };
    let read = read_log(&bytes);
    let mut rebuild = rebuild;
    let mut registry = Registry::default();
    let mut roots = Roots {
        archive,
        candles: candles.map(|root| (root, StockEvidence::new(root))),
    };
    for batch in &read.batches {
        let day = &batch.day;
        let given = withdrawn.lists(day.date, &day.source);
        if !given && let Err(detail) = check_batch(&mut roots, batch, &registry) {
            return rebuild.stop(Some(day.date), Some(day.source.clone()), detail);
        }
        if let Err(error) = registry.apply_batch(batch) {
            let detail = format!("the log's batch does not replay: {error}");
            return rebuild.stop(Some(day.date), Some(day.source.clone()), detail);
        }
        if given {
            rebuild.withdrawn += 1;
        } else {
            rebuild.source_days += 1;
            rebuild.keys += batch.keys.len() as u64;
        }
    }
    match read.tail {
        Tail::Clean => rebuild,
        Tail::Unfinished { offset, records } => {
            let detail = format!(
                "the log ends in an unfinished batch of {records} records at offset {offset}"
            );
            rebuild.stop(None, None, detail)
        }
        Tail::Torn { offset } => {
            let detail = format!("the log ends in a torn record at offset {offset}");
            rebuild.stop(None, None, detail)
        }
        Tail::Refused { offset, error } => {
            let detail = format!("the log is refused at offset {offset}: {error}");
            rebuild.stop(None, None, detail)
        }
    }
}

fn not_classified(source: &str, names: &[&str]) -> String {
    format!(
        "{source} cannot be derived again: no exchange is classified for {}",
        names.join(", ")
    )
}

struct Roots<'r> {
    archive: &'r Path,
    candles: Option<(&'r Path, StockEvidence<'r>)>,
}

fn derive_candle_again(
    candles: Option<&mut (&Path, StockEvidence<'_>)>,
    day: &DayRecord,
    registry: &Registry,
) -> Result<Batch, String> {
    let Some((root, stocks)) = candles else {
        return Err(format!(
            "{} cannot be derived again: no candle root is given",
            day.source
        ));
    };
    let place = place_of(&day.source, day.date)
        .ok_or_else(|| format!("{} is not a source of the candle files", day.source))?;
    if !root.join(place.relative()).is_file() {
        return Err(format!(
            "the candle files have no {} file for {}",
            day.source, day.date
        ));
    }
    derive_candle(root, &place, registry, stocks)
        .map_err(|reason| format!("the candle file is not registered again: {reason}"))
}

fn derive_again(
    roots: &mut Roots<'_>,
    day: &DayRecord,
    registry: &Registry,
) -> Result<Batch, String> {
    if is_candle_source(&day.source) {
        return derive_candle_again(roots.candles.as_mut(), day, registry);
    }
    let archive = roots.archive;
    let listed = |error: std::io::Error| format!("the archive could not be listed: {error}");
    let missing = || format!("the archive has no {} file for {}", day.source, day.date);
    let refused = |error: &dyn std::fmt::Display| format!("the archive refuses the day: {error}");
    if let Some(kind) = MatrixKind::from_folder(&day.source) {
        let files = matrix_day_files(archive, kind, day.date)
            .map_err(listed)?
            .ok_or_else(missing)?;
        return match derive_matrix(&scan_matrix_day(&files), registry) {
            Ok(MatrixDerived::Batch(batch)) => Ok(batch),
            Ok(MatrixDerived::Unclassified(underlyings)) => {
                let names: Vec<&str> = underlyings.iter().map(Underlying::name).collect();
                Err(not_classified(&day.source, &names))
            }
            Err(error) => Err(refused(&error)),
        };
    }
    let underlying = underlying_of(&day.source)
        .ok_or_else(|| format!("{} is not a source of the archive", day.source))?;
    let index = Index::classified(underlying)
        .ok_or_else(|| not_classified(&day.source, &[underlying.name()]))?;
    let files = chain_day_files(archive, underlying, day.date)
        .map_err(listed)?
        .ok_or_else(missing)?;
    derive(&scan_day_axes(&files), index.exchange, registry).map_err(|error| refused(&error))
}

fn check_batch(roots: &mut Roots<'_>, logged: &Batch, registry: &Registry) -> Result<(), String> {
    let day = &logged.day;
    let derived = derive_again(roots, day, registry)?;
    for (logged, derived) in logged.keys.iter().zip(&derived.keys) {
        if logged != derived {
            return Err(format!(
                "key {}: the log has {} as id {}, the archive gives {} as id {}",
                logged.id,
                logged.key.spelling(),
                logged.id,
                derived.key.spelling(),
                derived.id
            ));
        }
    }
    same(
        "the batch's number of new keys",
        &logged.keys.len(),
        &derived.keys.len(),
    )?;
    same(
        "the batch's attributes",
        &logged.attributes,
        &derived.attributes,
    )?;
    same_day(day, &derived.day)
}

fn same_day(logged: &DayRecord, derived: &DayRecord) -> Result<(), String> {
    same("the day record's date", &logged.date, &derived.date)?;
    same("the day record's source", &logged.source, &derived.source)?;
    same(
        "the day record's segments",
        &logged.segments,
        &derived.segments,
    )?;
    same(
        "the day record's expiry_date",
        &logged.expiry_date,
        &derived.expiry_date,
    )?;
    same("the day record's frames", &logged.frames, &derived.frames)?;
    same(
        "the day record's duplicates",
        &logged.duplicates,
        &derived.duplicates,
    )?;
    same(
        "the day record's refused",
        &logged.refused,
        &derived.refused,
    )?;
    same(
        "the day record's axis_untrusted",
        &logged.axis_untrusted,
        &derived.axis_untrusted,
    )?;
    same("the day record's ids", &logged.ids, &derived.ids)
}

fn same<T: PartialEq + Debug>(what: &str, logged: &T, derived: &T) -> Result<(), String> {
    if logged == derived {
        return Ok(());
    }
    Err(format!(
        "{what} is {logged:?} in the log and {derived:?} from the archive"
    ))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/rebuild.rs"]
mod tests;
#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/rebuild_withdrawn.rs"]
mod withdrawn_tests;

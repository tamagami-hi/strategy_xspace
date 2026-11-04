use super::manifest::{DayManifest, ManifestError, Published};
use super::publication::Expected;
use super::transcode::{Job, TranscodeError, transcode_chain};
use super::transcode_matrix::transcode_matrix;
use crate::archive::layout::{MatrixKind, list_chain_days, matrix_day_files};
use crate::registry::key::Index;
use crate::registry::table::Registry;
use std::collections::BTreeMap;

pub fn transcode_day(
    job: &Job<'_>,
    registry: &Registry,
    built_at_ms: u64,
    expected: Expected,
) -> Result<Published, TranscodeError> {
    let (archive, date) = (job.build.archive(), job.build.date());
    let mut sources = BTreeMap::new();
    let listing = list_chain_days(archive, None).map_err(ManifestError::from)?;
    for day in listing.days.iter().filter(|day| day.date == date) {
        if Index::classified(day.underlying).is_some() {
            let (source, manifest) = transcode_chain(job, day.underlying, registry)?;
            sources.insert(source, manifest);
        }
    }
    for kind in [MatrixKind::IndexFno, MatrixKind::Stocks] {
        if matrix_day_files(archive, kind, date)
            .map_err(ManifestError::from)?
            .is_some()
        {
            let (source, manifest) = transcode_matrix(job, kind, registry)?;
            sources.insert(source, manifest);
        }
    }
    let day = DayManifest::new(date, built_at_ms, sources)?;
    Ok(job.build.publish(&day, expected)?)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/transcode_day.rs"]
mod tests;

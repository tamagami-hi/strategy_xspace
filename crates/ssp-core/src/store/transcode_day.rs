use super::day_sources::DaySource;
use super::manifest::{DayManifest, ManifestError, Published};
use super::publication::Expected;
use super::transcode::{Job, TranscodeError, transcode_chain};
use super::transcode_matrix::transcode_matrix;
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
    let registered = DaySource::registered(archive, date, registry);
    for source in registered.map_err(ManifestError::from)? {
        let (source, manifest) = match source {
            DaySource::Chain(underlying) => transcode_chain(job, underlying, registry)?,
            DaySource::Matrix(kind) => transcode_matrix(job, kind, registry)?,
        };
        sources.insert(source, manifest);
    }
    let day = DayManifest::new(date, built_at_ms, sources)?;
    Ok(job.build.publish(&day, expected)?)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/transcode_day.rs"]
mod tests;

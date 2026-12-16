use super::day_sources::DaySource;
use super::manifest::{DayManifest, ManifestError, Published};
use super::publication::Expected;
use super::transcode::{Job, TranscodeError, transcode_chain};
use super::transcode_matrix::transcode_matrix;
use crate::scan::ScanIndex;
use std::collections::BTreeMap;

pub fn transcode_day(
    job: &Job<'_>,
    scans: &ScanIndex,
    built_at_ms: u64,
    expected: Expected,
) -> Result<Published, TranscodeError> {
    let (archive, date) = (job.build.archive(), job.build.date());
    let mut sources = BTreeMap::new();
    let accepted = DaySource::accepted(archive, date, scans);
    for source in accepted.map_err(ManifestError::from)? {
        let (source, manifest) = match source {
            DaySource::Chain(underlying) => transcode_chain(job, underlying)?,
            DaySource::Matrix(kind) => transcode_matrix(job, kind)?,
        };
        sources.insert(source, manifest);
    }
    let day = DayManifest::new(date, built_at_ms, sources)?;
    Ok(job.build.publish(&day, expected)?)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/transcode_day.rs"]
mod tests;

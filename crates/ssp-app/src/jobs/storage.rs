use ssp_core::backtest::{RunError, RunSummary};
use ssp_core::results::folder::PartialFolder;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const VIEW_FOLDER: &str = "view";

pub fn bytes_under(folder: &Path) -> io::Result<u64> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let mut total = 0;
    for entry in entries {
        let entry = entry?;
        total += if entry.file_type()?.is_dir() {
            bytes_under(&entry.path())?
        } else {
            entry.metadata()?.len()
        };
    }
    Ok(total)
}

pub fn output_bytes(folder: &Path) -> Option<i64> {
    let measured = bytes_under(folder).and_then(|all| {
        let view = bytes_under(&folder.join(VIEW_FOLDER))?;
        Ok(all - view)
    });
    match measured {
        Ok(bytes) => i64::try_from(bytes).ok(),
        Err(error) => {
            tracing::warn!("analysis: {} not measured: {error}", folder.display());
            None
        }
    }
}

pub(crate) fn run_into(
    partial: PartialFolder,
    run: impl FnOnce() -> Result<RunSummary, RunError>,
) -> Result<(RunSummary, PathBuf), String> {
    let summary = run().map_err(|error| error.to_string())?;
    let folder = partial.finish().map_err(|error| error.to_string())?;
    Ok((summary, folder))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/storage.rs"]
mod tests;

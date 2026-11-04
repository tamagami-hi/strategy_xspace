use std::fs;
use std::io;
use std::path::Path;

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

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/storage.rs"]
mod tests;

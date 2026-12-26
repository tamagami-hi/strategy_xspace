use crate::candles::names::Place;
use crate::whatif::lock::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

pub type Files = BTreeMap<PathBuf, u64>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inputs {
    pub files: u64,
    pub bytes: u64,
    pub sha256: String,
    pub admin_sha256: String,
}

impl Inputs {
    pub fn of(files: &Files, admin_sha256: &str) -> Self {
        let mut listing = String::new();
        for (path, bytes) in files {
            listing.push_str(&format!("{} {bytes}\n", path.display()));
        }
        Self {
            files: files.len() as u64,
            bytes: files.values().sum(),
            sha256: sha256_hex(listing.as_bytes()),
            admin_sha256: admin_sha256.to_string(),
        }
    }
}

pub(super) fn opens(root: &Path, relative: PathBuf) -> Result<(PathBuf, u64), String> {
    let path = root.join(&relative);
    let bytes = File::open(&path).and_then(|file| Ok(file.metadata()?.len()));
    let bytes = bytes.map_err(|error| format!("{} cannot be opened: {error}", path.display()))?;
    Ok((relative, bytes))
}

pub(super) fn sized(root: &Path, place: &Place) -> Option<(PathBuf, u64)> {
    let relative = place.relative();
    let bytes = std::fs::metadata(root.join(&relative)).ok()?.len();
    Some((relative, bytes))
}

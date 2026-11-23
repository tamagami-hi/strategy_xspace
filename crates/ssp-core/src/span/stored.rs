use super::compact;
use super::name::SpanName;
use super::read::read_span;
use super::refusal::Refusal;
use super::table::SpanTable;
use aws_lc_rs::digest::{SHA256, digest};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::fs;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use zstd::stream::read::Decoder;

static WRITES: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub name: SpanName,
    pub source: PathBuf,
    pub sha256: String,
    pub table: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error("{path}: {reason}")]
    Table { path: PathBuf, reason: String },
}

pub(super) fn verified(path: &Path, sha256: &str) -> Result<Vec<u8>, Refusal> {
    let bytes = fs::read(path).map_err(|error| Refusal::Read(error.to_string()))?;
    let mut found = String::new();
    for byte in digest(&SHA256, &bytes).as_ref() {
        write!(found, "{byte:02x}").map_err(|error| Refusal::Read(error.to_string()))?;
    }
    match found == sha256 {
        true => Ok(bytes),
        false => Err(Refusal::Hash {
            found,
            manifest: sha256.to_string(),
        }),
    }
}

impl Stored {
    pub fn open(&self, wanted: &BTreeSet<String>) -> Result<SpanTable, OpenError> {
        if let Some(table) = self.kept(wanted) {
            return Ok(table);
        }
        let mut table = self.parse()?;
        self.keep(&table)?;
        table
            .commodities
            .retain(|symbol, _| wanted.contains(symbol));
        Ok(table)
    }

    fn kept(&self, wanted: &BTreeSet<String>) -> Option<SpanTable> {
        let bytes = fs::read(&self.table).ok()?;
        match compact::decode(&bytes, &self.sha256, wanted) {
            Ok(table) => Some(table),
            Err(error) => {
                tracing::warn!(table = %self.table.display(), %error, "span: the compact table is made again");
                None
            }
        }
    }

    pub fn parse(&self) -> Result<SpanTable, Refusal> {
        let bytes = verified(&self.source, &self.sha256)?;
        let decoder =
            Decoder::new(bytes.as_slice()).map_err(|error| Refusal::Read(error.to_string()))?;
        read_span(BufReader::new(decoder), self.name)
    }

    fn keep(&self, table: &SpanTable) -> Result<(), OpenError> {
        let failed = |reason: String| OpenError::Table {
            path: self.table.clone(),
            reason,
        };
        let bytes =
            compact::encode(table, &self.sha256).map_err(|error| failed(error.to_string()))?;
        write_whole(&self.table, &bytes).map_err(|error| failed(error.to_string()))
    }
}

fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let write = WRITES.fetch_add(1, Ordering::Relaxed);
    let partial = folder.join(format!(".{name}.{}-{write}.partial", process::id()));
    fs::write(&partial, bytes)?;
    fs::rename(&partial, path)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/span/stored.rs"]
mod tests;

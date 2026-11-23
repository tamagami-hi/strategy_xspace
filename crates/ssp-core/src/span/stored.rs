use super::compact;
use super::name::SpanName;
use super::read::read_span;
use super::refusal::{Refusal, unread};
use super::table::SpanTable;
use aws_lc_rs::digest::{SHA256, digest};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::fs;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Mutex, PoisonError};
use zstd::stream::read::Decoder;

const PARTIAL: &str = ".partial";
static WRITING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub name: SpanName,
    pub source: PathBuf,
    pub sha256: String,
    pub table: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub table: SpanTable,
    pub unkept: Option<String>,
}

pub(super) fn verified(path: &Path, sha256: &str) -> Result<Vec<u8>, Refusal> {
    let bytes = fs::read(path).map_err(|error| unread(&error))?;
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
    pub fn open(&self, wanted: &BTreeSet<String>) -> Result<Opened, Refusal> {
        if let Some(table) = self.kept(wanted) {
            return Ok(Opened {
                table,
                unkept: None,
            });
        }
        let mut table = self.parse()?;
        let unkept = self.keep(&table).err();
        table
            .commodities
            .retain(|symbol, _| wanted.contains(symbol));
        Ok(Opened { table, unkept })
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

    fn keep(&self, table: &SpanTable) -> Result<(), String> {
        let failed = |reason: String| format!("{}: {reason}", self.table.display());
        let bytes =
            compact::encode(table, &self.sha256).map_err(|error| failed(error.to_string()))?;
        write_whole(&self.table, &bytes).map_err(|error| failed(error.to_string()))
    }
}

fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let hidden = format!(".{name}.");
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    remove_leftovers(folder, &hidden)?;
    let partial = folder.join(format!("{hidden}{}{PARTIAL}", process::id()));
    fs::write(&partial, bytes)?;
    fs::rename(&partial, path)
}

fn remove_leftovers(folder: &Path, hidden: &str) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(hidden) && name.ends_with(PARTIAL) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/span/stored.rs"]
mod tests;

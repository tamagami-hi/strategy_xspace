use crate::registry::bytes::header;
use crate::registry::error::RegistryError;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::record::Batch;
use crate::registry::table::Registry;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const LOCK_FILE: &str = "registry.lock";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    pub created: bool,
    pub created_unix_ms: u64,
    pub truncated_bytes: u64,
}

#[derive(Debug)]
pub struct RegistryWriter {
    lock: File,
    log: File,
    log_path: PathBuf,
    registry: Registry,
    opened: Opened,
    broken: bool,
}

impl RegistryWriter {
    pub fn open(folder: &Path) -> Result<Self, RegistryError> {
        if !folder.is_dir() {
            return Err(RegistryError::NoFolder(folder.display().to_string()));
        }
        let lock = hold_lock(&folder.join(LOCK_FILE))?;
        let log_path = folder.join(LOG_FILE);
        let mut log = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&log_path)
            .map_err(|error| io_error("open", &log_path, &error))?;
        let mut bytes = Vec::new();
        log.read_to_end(&mut bytes)
            .map_err(|error| io_error("read", &log_path, &error))?;
        let read = read_log(&bytes);
        if let Tail::Refused { offset, error } = read.tail {
            return Err(RegistryError::Refused {
                file: log_path.display().to_string(),
                offset,
                error,
            });
        }
        let truncated_bytes = read.length - read.committed;
        if truncated_bytes > 0 {
            log.set_len(read.committed)
                .map_err(|error| io_error("truncate", &log_path, &error))?;
        }
        let created_unix_ms = match read.created_unix_ms {
            Some(created) => created,
            None => {
                let now = now_unix_ms();
                log.write_all(&header(now))
                    .map_err(|error| io_error("write", &log_path, &error))?;
                now
            }
        };
        let created = read.created_unix_ms.is_none();
        if created || truncated_bytes > 0 {
            log.sync_all()
                .map_err(|error| io_error("fsync", &log_path, &error))?;
        }
        if created {
            File::open(folder)
                .and_then(|folder| folder.sync_all())
                .map_err(|error| io_error("fsync", folder, &error))?;
        }
        Ok(Self {
            lock,
            log,
            log_path,
            registry: read.registry,
            opened: Opened {
                created,
                created_unix_ms,
                truncated_bytes,
            },
            broken: false,
        })
    }

    pub fn opened(&self) -> Opened {
        self.opened
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn log_path(&self) -> &Path {
        &self.log_path
    }

    pub fn append(&mut self, batches: &[Batch]) -> Result<(), RegistryError> {
        if self.broken {
            return Err(RegistryError::Broken);
        }
        if batches.is_empty() {
            return Ok(());
        }
        let mut registry = self.registry.clone();
        let mut buffer = Vec::new();
        for batch in batches {
            registry.apply_batch(batch).map_err(RegistryError::Batch)?;
            batch.encode_into(&mut buffer);
        }
        let written = self
            .log
            .write_all(&buffer)
            .and_then(|()| self.log.sync_all());
        if let Err(error) = written {
            self.broken = true;
            return Err(io_error("append to", &self.log_path, &error));
        }
        self.registry = registry;
        Ok(())
    }
}

impl Drop for RegistryWriter {
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}

pub(crate) fn hold_lock(path: &Path) -> Result<File, RegistryError> {
    let lock = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)
        .map_err(|error| io_error("open", path, &error))?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => Err(RegistryError::Locked(path.display().to_string())),
        Err(TryLockError::Error(error)) => Err(io_error("lock", path, &error)),
    }
}

fn io_error(action: &str, path: &Path, error: &io::Error) -> RegistryError {
    RegistryError::Io(format!("could not {action} {}: {error}", path.display()))
}

fn now_unix_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/writer.rs"]
mod tests;

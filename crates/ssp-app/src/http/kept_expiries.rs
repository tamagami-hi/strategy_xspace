use serde::{Deserialize, Serialize};
use ssp_core::archive::layout::parse_date;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use time::{Date, OffsetDateTime};

const VERSION: u32 = 1;
const PARTIAL: &str = "json.partial";
const LEFT_ALONE: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    bytes: u64,
    modified_ns: Option<i64>,
}

impl Stamp {
    pub fn of(file: &Path) -> io::Result<Self> {
        let found = fs::metadata(file)?;
        let modified = found.modified().ok().map(OffsetDateTime::from);
        Ok(Self {
            bytes: found.len(),
            modified_ns: modified.and_then(|at| i64::try_from(at.unix_timestamp_nanos()).ok()),
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct Kept {
    stamp: Stamp,
    expiry: Date,
}

#[derive(Debug, Serialize, Deserialize)]
struct KeptDay {
    #[serde(flatten)]
    stamp: Stamp,
    expiry: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct KeptFile {
    version: u32,
    days: BTreeMap<String, KeptDay>,
}

#[derive(Debug, Default)]
pub struct Retry {
    failed_at: Option<Instant>,
}

impl Retry {
    pub fn is_due(&self, now: Instant) -> bool {
        self.failed_at.is_none_or(|at| now >= at + LEFT_ALONE)
    }

    pub fn worked(&mut self) {
        self.failed_at = None;
    }

    pub fn failed(&mut self, now: Instant) -> bool {
        self.failed_at.replace(now).is_none()
    }
}

#[derive(Debug, Default)]
pub struct Days {
    file: Option<PathBuf>,
    loaded: bool,
    held: BTreeMap<Date, Kept>,
    unsaved: bool,
}

impl Days {
    pub fn load(&mut self, file: impl FnOnce() -> Option<PathBuf>, stands: impl Fn(Date) -> bool) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.file = file();
        let Some(file) = &self.file else {
            return;
        };
        match read(file) {
            Ok(mut held) => {
                held.retain(|date, _| stands(*date));
                self.held = held;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => tracing::warn!(
                "{} is not read, so each chain's expiry is read again: {error}",
                file.display()
            ),
        }
    }

    pub fn forget(&mut self, date: Date) {
        self.held.remove(&date);
    }

    pub fn held(&self, date: Date, stamp: Stamp) -> Option<Date> {
        let kept = self.held.get(&date).filter(|kept| kept.stamp == stamp);
        kept.map(|kept| kept.expiry)
    }

    pub fn hold(&mut self, date: Date, stamp: Stamp, expiry: Date) {
        self.held.insert(date, Kept { stamp, expiry });
        self.unsaved = true;
    }

    pub fn unsaved(&self) -> Option<PathBuf> {
        self.file.clone().filter(|_| self.unsaved)
    }

    pub fn write(&mut self) -> io::Result<()> {
        if let Some(file) = &self.file {
            write(file, &self.held)?;
        }
        self.unsaved = false;
        Ok(())
    }
}

fn refused(what: String) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, what)
}

fn read(file: &Path) -> io::Result<BTreeMap<Date, Kept>> {
    let kept: KeptFile = serde_json::from_slice(&fs::read(file)?)?;
    if kept.version != VERSION {
        return Err(refused(format!("its version is {}", kept.version)));
    }
    let date = |text: &str| parse_date(text).ok_or_else(|| refused(format!("{text:?} is no date")));
    let days = kept.days.iter().map(|(day, held)| {
        let (stamp, expiry) = (held.stamp, date(&held.expiry)?);
        Ok((date(day)?, Kept { stamp, expiry }))
    });
    days.collect()
}

fn write(file: &Path, held: &BTreeMap<Date, Kept>) -> io::Result<()> {
    let days = held.iter().map(|(day, kept)| {
        let (stamp, expiry) = (kept.stamp, kept.expiry.to_string());
        (day.to_string(), KeptDay { stamp, expiry })
    });
    let kept = KeptFile {
        version: VERSION,
        days: days.collect(),
    };
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let partial = file.with_extension(PARTIAL);
    fs::write(&partial, serde_json::to_vec(&kept)?)?;
    fs::rename(&partial, file)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/kept_expiries.rs"]
mod tests;

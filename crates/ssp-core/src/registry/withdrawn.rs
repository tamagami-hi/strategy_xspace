use crate::registry::error::RegistryError;
use crate::registry::log::{LOG_FILE, read_log};
use crate::registry::writer::{LOCK_FILE, hold_lock};
use crate::results::settings::iso_date;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use time::Date;

pub const WITHDRAWN_FILE: &str = "withdrawn.v1.json";
pub const PARTIAL_FILE: &str = "withdrawn.v1.json.partial";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithdrawnDay {
    #[serde(with = "iso_date")]
    pub date: Date,
    pub source: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Withdrawn {
    pub source_days: Vec<WithdrawnDay>,
}

impl Withdrawn {
    pub fn lists(&self, date: Date, source: &str) -> bool {
        self.source_days
            .iter()
            .any(|day| day.date == date && day.source == source)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub from: Date,
    pub to: Date,
    pub source: Option<String>,
    pub reason: String,
}

impl Selection {
    fn holds(&self, date: Date, source: &str) -> bool {
        let in_range = self.from <= date && date <= self.to;
        in_range && self.source.as_deref().is_none_or(|named| named == source)
    }

    fn described(&self) -> String {
        let source = self.source.as_deref().unwrap_or("of any source");
        format!("{source} from {} to {}", self.from, self.to)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub listed: Vec<WithdrawnDay>,
    pub withdrawn: Withdrawn,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WithdrawError {
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error("{0}")]
    List(String),
    #[error("the registry holds no source-day {0}")]
    NoneRegistered(String),
}

pub fn read_withdrawn(folder: &Path) -> Result<Withdrawn, String> {
    let path = folder.join(WITHDRAWN_FILE);
    let named = path.display();
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Withdrawn::default()),
        Err(error) => {
            return Err(format!(
                "the withdrawn list {named} could not be read: {error}"
            ));
        }
    };
    let withdrawn: Withdrawn = serde_json::from_str(&text)
        .map_err(|error| format!("the withdrawn list {named} does not parse: {error}"))?;
    match withdrawn
        .source_days
        .iter()
        .find(|day| day.reason.trim().is_empty())
    {
        Some(day) => Err(format!(
            "the withdrawn list {named} names {} {} without a reason",
            day.source, day.date
        )),
        None => Ok(withdrawn),
    }
}

pub fn withdraw(folder: &Path, selection: &Selection) -> Result<Listed, WithdrawError> {
    let _lock = hold_lock(&folder.join(LOCK_FILE))?;
    let log = folder.join(LOG_FILE);
    let bytes = fs::read(&log)
        .map_err(|error| RegistryError::Io(format!("could not read {}: {error}", log.display())))?;
    let listed: Vec<WithdrawnDay> = read_log(&bytes)
        .batches
        .iter()
        .map(|batch| &batch.day)
        .filter(|day| selection.holds(day.date, &day.source))
        .map(|day| WithdrawnDay {
            date: day.date,
            source: day.source.clone(),
            reason: selection.reason.clone(),
        })
        .collect();
    if listed.is_empty() {
        return Err(WithdrawError::NoneRegistered(selection.described()));
    }
    let earlier = read_withdrawn(folder).map_err(WithdrawError::List)?;
    let kept = earlier.source_days.into_iter().filter(|day| {
        !listed
            .iter()
            .any(|new| new.date == day.date && new.source == day.source)
    });
    let mut source_days: Vec<WithdrawnDay> = kept.chain(listed.iter().cloned()).collect();
    source_days.sort_by(|a, b| (a.date, &a.source).cmp(&(b.date, &b.source)));
    let withdrawn = Withdrawn { source_days };
    write_withdrawn(folder, &withdrawn)?;
    Ok(Listed { listed, withdrawn })
}

fn write_withdrawn(folder: &Path, withdrawn: &Withdrawn) -> Result<(), RegistryError> {
    let path = folder.join(WITHDRAWN_FILE);
    let partial = folder.join(PARTIAL_FILE);
    let mut text = serde_json::to_vec_pretty(withdrawn)
        .map_err(|error| RegistryError::Io(format!("could not encode the list: {error}")))?;
    text.push(b'\n');
    File::create(&partial)
        .and_then(|mut file| file.write_all(&text).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&partial, &path))
        .and_then(|()| File::open(folder)?.sync_all())
        .map_err(|error| RegistryError::Io(format!("could not write {}: {error}", path.display())))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/withdrawn.rs"]
mod tests;

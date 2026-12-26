use crate::whatif::inputs::Inputs;
use crate::whatif::lock::Question;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub question: Question,
    #[serde(with = "time::serde::rfc3339")]
    pub opened_at: OffsetDateTime,
    pub commit: String,
    pub code_version: String,
    pub rule_sha256: String,
    pub marks_sha256: String,
    pub inputs: Inputs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub at: OffsetDateTime,
    pub commit: String,
    pub code_version: String,
    pub rule_sha256: String,
    pub marks_sha256: String,
    pub inputs: Inputs,
}

#[derive(Debug, thiserror::Error)]
pub enum LockError {
    #[error("{0} does not exist: the record of openings is made once, by hand, as []")]
    NoRecord(String),
    #[error(
        "{name} was opened at {at}, and each question is opened once: it may be asked again only \
         with everything as it was then, and its {changed} changed",
        name = question.name()
    )]
    AlreadyOpened {
        question: Question,
        at: OffsetDateTime,
        changed: String,
    },
    #[error("{0} is no record of openings")]
    Unreadable(String),
    #[error(
        "{0} stands: another exam is opening a question, or one was cut off before it opened \
         anything; remove it once no exam is running"
    )]
    Held(String),
    #[error("the record of the opening could not be written: {0}")]
    Write(#[from] io::Error),
}

#[derive(Debug)]
pub struct Opened {
    opening: Opening,
}

impl Opened {
    pub fn question(&self) -> Question {
        self.opening.question
    }

    pub fn opening(&self) -> &Opening {
        &self.opening
    }
}

impl Asked {
    fn opening(self, question: Question) -> Opening {
        Opening {
            question,
            opened_at: self.at,
            commit: self.commit,
            code_version: self.code_version,
            rule_sha256: self.rule_sha256,
            marks_sha256: self.marks_sha256,
            inputs: self.inputs,
        }
    }
}

impl Opening {
    fn changed(&self, now: &Self) -> Vec<&'static str> {
        let files = |opening: &Self| (opening.inputs.files, opening.inputs.sha256.clone());
        let same = [
            ("commit", self.commit == now.commit),
            ("build", self.code_version == now.code_version),
            ("rule", self.rule_sha256 == now.rule_sha256),
            ("marks", self.marks_sha256 == now.marks_sha256),
            ("files", files(self) == files(now)),
            (
                "admin rows",
                self.inputs.admin_sha256 == now.inputs.admin_sha256,
            ),
        ];
        let changed = same.into_iter().filter(|(_, same)| !same);
        changed.map(|(what, _)| what).collect()
    }
}

pub fn openings(record: &Path) -> Result<Vec<Opening>, LockError> {
    let named = record.display().to_string();
    let bytes = fs::read(record).map_err(|error| match error.kind() {
        ErrorKind::NotFound => LockError::NoRecord(named.clone()),
        _ => LockError::Unreadable(format!("{named}: {error}")),
    })?;
    serde_json::from_slice(&bytes)
        .map_err(|error| LockError::Unreadable(format!("{named}: {error}")))
}

pub fn may_open(question: Question, asked: Asked, record: &Path) -> Result<Opening, LockError> {
    let opening = asked.opening(question);
    allowed(&opening, &openings(record)?).map(|()| opening)
}

fn allowed(opening: &Opening, held: &[Opening]) -> Result<(), LockError> {
    let same = |before: &&Opening| before.question == opening.question;
    for before in held.iter().filter(same) {
        let changed = before.changed(opening);
        if !changed.is_empty() {
            return Err(LockError::AlreadyOpened {
                question: opening.question,
                at: before.opened_at,
                changed: changed.join(", "),
            });
        }
    }
    Ok(())
}

pub fn open(question: Question, asked: Asked, record: &Path) -> Result<Opened, LockError> {
    let record = Record::hold(record)?;
    let mut held = openings(&record.path)?;
    let opening = asked.opening(question);
    allowed(&opening, &held)?;
    held.push(opening.clone());
    record.write(&held)?;
    Ok(Opened { opening })
}

struct Record {
    path: PathBuf,
    folder: File,
    partial: Partial,
}

struct Partial {
    path: PathBuf,
    file: File,
    renamed: bool,
}

impl Drop for Partial {
    fn drop(&mut self) {
        if self.renamed {
            return;
        }
        if let Err(error) = fs::remove_file(&self.path) {
            tracing::warn!("openings: {} stayed: {error}", self.path.display());
        }
    }
}

impl Record {
    fn hold(record: &Path) -> Result<Self, LockError> {
        let path = record.canonicalize().map_err(|error| match error.kind() {
            ErrorKind::NotFound => LockError::NoRecord(record.display().to_string()),
            _ => LockError::Write(error),
        })?;
        let unnamed = || LockError::Unreadable(path.display().to_string());
        let (folder, name) = path.parent().zip(path.file_name()).ok_or_else(unnamed)?;
        let partial = folder.join(format!(".{}.partial", name.to_string_lossy()));
        let folder = File::open(folder)?;
        let file = File::create_new(&partial).map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists => LockError::Held(partial.display().to_string()),
            _ => LockError::Write(error),
        })?;
        Ok(Self {
            path,
            folder,
            partial: Partial {
                path: partial,
                file,
                renamed: false,
            },
        })
    }

    fn write(mut self, openings: &[Opening]) -> Result<(), LockError> {
        let file = &mut self.partial.file;
        serde_json::to_writer_pretty(&mut *file, openings).map_err(io::Error::from)?;
        writeln!(file)?;
        file.sync_all()?;
        fs::rename(&self.partial.path, &self.path)?;
        self.partial.renamed = true;
        Ok(self.folder.sync_all()?)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/openings.rs"]
pub(crate) mod tests;

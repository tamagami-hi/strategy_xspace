use crate::candles::calendar::Calendar;
use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, Timeframe};
use crate::candles::read::{CandleDay, ChainDay, Rows, read_candles, read_chain};
use crate::exchange::INDIA_VIX;
use crate::whatif::days::{Day, FreeDay, FreeSpot, Index, Listing, Lock, TradingDays, listed};
use aws_lc_rs::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use time::{Date, OffsetDateTime};

pub const RULE_FILE: &str = "rule.json";
pub const OPENINGS_FILE: &str = "openings.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
    #[serde(rename = "rule_2024")]
    Rule2024,
    RuleSensex,
    RuleQuotes,
    #[serde(rename = "paths_2024")]
    Paths2024,
    #[serde(rename = "paths_since_sep_2026")]
    PathsSinceSep2026,
}

impl Question {
    pub const ALL: [Self; 5] = [
        Self::Rule2024,
        Self::RuleSensex,
        Self::RuleQuotes,
        Self::Paths2024,
        Self::PathsSinceSep2026,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Rule2024 => "rule_2024",
            Self::RuleSensex => "rule_sensex",
            Self::RuleQuotes => "rule_quotes",
            Self::Paths2024 => "paths_2024",
            Self::PathsSinceSep2026 => "paths_since_sep_2026",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|question| question.name() == name)
    }

    pub fn index(self) -> Index {
        match self {
            Self::RuleSensex => Index::Sensex,
            _ => Index::Nifty,
        }
    }

    fn lock(self) -> Lock {
        match self {
            Self::Rule2024 | Self::Paths2024 => Lock::Year2024,
            Self::RuleSensex => Lock::Sensex,
            Self::RuleQuotes | Self::PathsSinceSep2026 => Lock::SinceSeptember2026,
        }
    }

    pub fn covers(self, date: Date) -> bool {
        Lock::on(self.index(), date) == Some(self.lock())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub question: Question,
    #[serde(with = "time::serde::rfc3339")]
    pub opened_at: OffsetDateTime,
    pub commit: String,
    pub rule_sha256: String,
    pub marks_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub at: OffsetDateTime,
    pub commit: String,
    pub marks_sha256: String,
}

#[derive(Debug, thiserror::Error)]
pub enum LockError {
    #[error("no rule is chosen: {0} holds no rule.json")]
    NoRule(String),
    #[error("{name} was opened at {at}, and each question is opened once", name = question.name())]
    AlreadyOpened {
        question: Question,
        at: OffsetDateTime,
    },
    #[error("{0} is no record of openings")]
    Unreadable(String),
    #[error("the record of the opening could not be written: {0}")]
    Write(#[from] io::Error),
}

#[derive(Debug)]
pub struct Opened {
    question: Question,
}

#[derive(Debug, Clone, Copy)]
pub struct OpenedDay<'a> {
    day: Day,
    opened: &'a Opened,
}

mod sealed {
    pub trait Sealed {}
}

pub trait Permit: sealed::Sealed + Sync {
    fn index(&self) -> Index;

    fn date(&self) -> Date;
}

pub trait ChainPermit: Permit {
    fn day(&self) -> &Day;
}

impl sealed::Sealed for FreeDay {}
impl sealed::Sealed for FreeSpot {}
impl sealed::Sealed for OpenedDay<'_> {}

impl Permit for FreeDay {
    fn index(&self) -> Index {
        Index::Nifty
    }

    fn date(&self) -> Date {
        self.day().date
    }
}

impl Permit for FreeSpot {
    fn index(&self) -> Index {
        Index::Nifty
    }

    fn date(&self) -> Date {
        FreeSpot::date(*self)
    }
}

impl Permit for OpenedDay<'_> {
    fn index(&self) -> Index {
        self.opened.question.index()
    }

    fn date(&self) -> Date {
        self.day.date
    }
}

impl ChainPermit for FreeDay {
    fn day(&self) -> &Day {
        FreeDay::day(self)
    }
}

impl ChainPermit for OpenedDay<'_> {
    fn day(&self) -> &Day {
        &self.day
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn openings(folder: &Path) -> Result<Vec<Opening>, LockError> {
    let path = folder.join(OPENINGS_FILE);
    let unreadable =
        |detail: String| LockError::Unreadable(format!("{}: {detail}", path.display()));
    match fs::read(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(unreadable(error.to_string())),
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| unreadable(error.to_string())),
    }
}

pub fn open(question: Question, asked: Asked, folder: &Path) -> Result<Opened, LockError> {
    let rule = fs::read(folder.join(RULE_FILE))
        .map_err(|_| LockError::NoRule(folder.display().to_string()))?;
    let mut held = openings(folder)?;
    if let Some(before) = held.iter().find(|opening| opening.question == question) {
        return Err(LockError::AlreadyOpened {
            question,
            at: before.opened_at,
        });
    }
    held.push(Opening {
        question,
        opened_at: asked.at,
        commit: asked.commit,
        rule_sha256: sha256_hex(&rule),
        marks_sha256: asked.marks_sha256,
    });
    written(folder, &held)?;
    Ok(Opened { question })
}

fn written(folder: &Path, openings: &[Opening]) -> io::Result<()> {
    let partial = folder.join(format!(".{OPENINGS_FILE}.partial"));
    let mut file = File::create_new(&partial)?;
    serde_json::to_writer_pretty(&mut file, openings)?;
    writeln!(file)?;
    file.sync_all()?;
    fs::rename(&partial, folder.join(OPENINGS_FILE))?;
    File::open(folder)?.sync_all()
}

impl Opened {
    pub fn question(&self) -> Question {
        self.question
    }

    pub fn days(
        &self,
        calendar: &Calendar,
        trading: &TradingDays,
        expiries: impl FnOnce(&[Date]) -> BTreeMap<Date, Date>,
    ) -> Listing<OpenedDay<'_>> {
        let listed = listed(
            calendar,
            trading,
            |date| self.question.covers(date),
            expiries,
        );
        let opened = |day| OpenedDay { day, opened: self };
        Listing {
            days: listed.days.into_iter().map(opened).collect(),
            left_out: listed.left_out,
        }
    }
}

pub fn chain_of(root: &Path, permit: &impl ChainPermit) -> Result<ChainDay, CandleFileError> {
    read_chain(root, &place(permit, Segment::Chain, permit.index()))
}

pub fn spot_of(root: &Path, permit: &impl Permit) -> Result<CandleDay, CandleFileError> {
    read_candles(
        root,
        &place(permit, Segment::Index, permit.index()),
        Rows::All,
    )
}

pub fn vix_of(root: &Path, permit: &impl Permit) -> Result<CandleDay, CandleFileError> {
    read_candles(root, &vix_place(permit), Rows::All)
}

pub(super) fn vix_place(permit: &impl Permit) -> Place {
    Place {
        folder: Some(INDIA_VIX.to_string()),
        ..place(permit, Segment::Index, Index::Nifty)
    }
}

pub(super) fn place(permit: &impl Permit, segment: Segment, index: Index) -> Place {
    Place {
        timeframe: Timeframe::MINUTE,
        segment,
        exchange: index.exchange(),
        folder: Some(index.name().to_string()),
        date: permit.date(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/lock.rs"]
mod tests;

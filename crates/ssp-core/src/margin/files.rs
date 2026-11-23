use super::day::FileRead;
use super::sessions::previous_session;
use super::unknown::Unknown;
use crate::exchange::Exchange;
use crate::span::elm::ElmDay;
use crate::span::elm::stored::{ElmFile, open};
use crate::span::folder::{Published, SpanDay, SpanFolder};
use crate::span::name::Kind;
use crate::span::refusal::Refused;
use crate::span::stored::OpenError;
use crate::span::table::SpanTable;
use crate::tables::HolidayRow;
use std::collections::BTreeSet;
use time::Date;

pub(super) struct Shelf<'a> {
    pub(super) folder: &'a SpanFolder,
    pub(super) holidays: &'a [HolidayRow],
}

#[derive(Debug)]
pub(super) struct InForce {
    pub(super) name: String,
    pub(super) from: u64,
    pub(super) prior: bool,
    sha256: Option<String>,
    table: Result<SpanTable, String>,
}

#[derive(Debug)]
pub(super) struct Clearing {
    files: Vec<InForce>,
    pub(super) elm: Result<ElmDay, Unknown>,
    pub(super) elm_files: Vec<FileRead>,
}

fn refused(file: Refused) -> Unknown {
    Unknown::FileRefused {
        file: file.file,
        why: file.refusal.to_string(),
    }
}

fn unread(file: Refused, prior: bool) -> InForce {
    InForce {
        name: file.file,
        from: 0,
        prior,
        sha256: None,
        table: Err(file.refusal.to_string()),
    }
}

fn opened(
    published: &Published,
    wanted: &BTreeSet<String>,
    prior: bool,
) -> Result<InForce, OpenError> {
    let (from, table) = match published.stored.open(wanted) {
        Ok(table) => (published.in_force(table.created), Ok(table)),
        Err(OpenError::Refused(refusal)) => (published.earliest(), Err(refusal.to_string())),
        Err(error) => return Err(error),
    };
    Ok(InForce {
        name: published.stored.name.stem(),
        from,
        prior,
        sha256: Some(published.stored.sha256.clone()),
        table,
    })
}

fn elm_read(file: &ElmFile) -> FileRead {
    FileRead {
        file: file.name(),
        sha256: Some(file.sha256.clone()),
    }
}

impl InForce {
    pub(super) fn read(&self) -> FileRead {
        FileRead {
            file: self.name.clone(),
            sha256: self.sha256.clone(),
        }
    }

    pub(super) fn table(&self) -> Result<&SpanTable, Unknown> {
        self.table.as_ref().map_err(|why| Unknown::FileRefused {
            file: self.name.clone(),
            why: why.clone(),
        })
    }
}

impl Shelf<'_> {
    pub(super) fn open(
        &self,
        exchange: Exchange,
        date: Date,
        wanted: &BTreeSet<String>,
        until: u64,
    ) -> Result<Clearing, OpenError> {
        match self.folder.day(exchange, date) {
            Err(file) => Ok(Clearing {
                elm: Err(refused(file.clone())),
                files: vec![unread(file, false)],
                elm_files: Vec::new(),
            }),
            Ok(None) => Ok(Clearing {
                files: self.prior(exchange, date, wanted)?,
                elm: Ok(ElmDay::default()),
                elm_files: Vec::new(),
            }),
            Ok(Some(day)) => self.of_day(exchange, &day, wanted, until),
        }
    }

    fn of_day(
        &self,
        exchange: Exchange,
        day: &SpanDay,
        wanted: &BTreeSet<String>,
        until: u64,
    ) -> Result<Clearing, OpenError> {
        let own = |published: &&Published| Kind::DAY.contains(&published.kind());
        let begins = day.spans.iter().any(|p| p.kind() == Kind::BeginOfDay);
        let mut files = match begins {
            true => Vec::new(),
            false => self.prior(exchange, day.date, wanted)?,
        };
        for published in day.spans.iter().filter(own) {
            if published.earliest() <= until {
                files.push(opened(published, wanted, false)?);
            }
        }
        let (contracts, stocks) = (day.contract_elm.as_ref(), day.stock_elm.as_ref());
        Ok(Clearing {
            files,
            elm: open(day.date, wanted, contracts, stocks).map_err(refused),
            elm_files: [contracts, stocks]
                .into_iter()
                .flatten()
                .map(elm_read)
                .collect(),
        })
    }

    fn prior(
        &self,
        exchange: Exchange,
        date: Date,
        wanted: &BTreeSet<String>,
    ) -> Result<Vec<InForce>, OpenError> {
        let holds = |earlier| self.folder.holds(exchange, earlier);
        let Some(session) = previous_session(date, exchange, self.holidays, holds) else {
            return Ok(Vec::new());
        };
        let day = match self.folder.day(exchange, session) {
            Ok(day) => day,
            Err(file) => return Ok(vec![unread(file, true)]),
        };
        let spans = day.into_iter().flat_map(|day| day.spans);
        spans
            .filter(|published| published.kind().is_settlement())
            .map(|published| opened(&published, wanted, true))
            .collect()
    }
}

impl Clearing {
    pub(super) fn at(&self, second: u64) -> Option<&InForce> {
        self.files.iter().rev().find(|file| file.from <= second)
    }

    pub(super) fn seconds(&self) -> impl Iterator<Item = u64> {
        self.files.iter().map(|file| file.from)
    }
}

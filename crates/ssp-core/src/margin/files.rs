use super::day::FileRead;
use super::sessions::previous_session;
use super::unknown::Unknown;
use crate::exchange::Exchange;
use crate::span::elm::ElmDay;
use crate::span::elm::stored::{ElmFile, open};
use crate::span::folder::{Published, SpanDay, SpanFolder};
use crate::span::name::Kind;
use crate::span::refusal::{Refusal, Refused};
use crate::span::table::SpanTable;
use crate::tables::HolidayRow;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use time::Date;

pub(super) struct Shelf<'a> {
    pub(super) folder: &'a SpanFolder,
    pub(super) holidays: &'a [HolidayRow],
    pub(super) warned: &'a Cell<bool>,
}

#[derive(Debug)]
pub(super) struct InForce {
    pub(super) name: String,
    pub(super) from: u64,
    pub(super) prior: bool,
    pub(super) partial: bool,
    sha256: Option<String>,
    table: Result<SpanTable, Refusal>,
}

#[derive(Debug)]
pub(super) struct Clearing {
    files: Vec<InForce>,
    pub(super) partial: bool,
    pub(super) elm: Result<ElmDay, Unknown>,
    pub(super) elm_files: Vec<FileRead>,
}

fn unknown(file: &str, refusal: &Refusal) -> Unknown {
    let file = file.to_string();
    match refusal {
        Refusal::Unreadable(why) => Unknown::Unreadable {
            file,
            why: why.clone(),
        },
        refused => Unknown::FileRefused {
            file,
            why: refused.to_string(),
        },
    }
}

fn refused(file: Refused) -> Unknown {
    unknown(&file.file, &file.refusal)
}

fn unread(file: Refused, prior: bool) -> InForce {
    InForce {
        name: file.file,
        from: 0,
        prior,
        partial: false,
        sha256: None,
        table: Err(file.refusal),
    }
}

fn elm_read(file: &ElmFile, partial: bool) -> FileRead {
    FileRead {
        file: file.name(),
        sha256: Some(file.sha256.clone()),
        partial,
    }
}

impl InForce {
    pub(super) fn read(&self) -> FileRead {
        FileRead {
            file: self.name.clone(),
            sha256: self.sha256.clone(),
            partial: self.partial,
        }
    }

    pub(super) fn table(&self) -> Result<&SpanTable, Unknown> {
        let refusal = self.table.as_ref();
        refusal.map_err(|refusal| unknown(&self.name, refusal))
    }
}

impl Shelf<'_> {
    pub(super) fn open(
        &self,
        exchange: Exchange,
        date: Date,
        wanted: &BTreeSet<String>,
        held: RangeInclusive<u64>,
    ) -> Clearing {
        match self.folder.day(exchange, date) {
            Err(file) => Clearing {
                elm: Err(refused(file.clone())),
                partial: false,
                files: vec![unread(file, false)],
                elm_files: Vec::new(),
            },
            Ok(None) => Clearing {
                files: self.prior(exchange, date, wanted),
                partial: false,
                elm: Ok(ElmDay::default()),
                elm_files: Vec::new(),
            },
            Ok(Some(day)) => self.of_day(exchange, &day, wanted, held),
        }
    }

    fn of_day(
        &self,
        exchange: Exchange,
        day: &SpanDay,
        wanted: &BTreeSet<String>,
        held: RangeInclusive<u64>,
    ) -> Clearing {
        let of_day = |published: &&Published| {
            Kind::DAY.contains(&published.kind()) && published.earliest() <= *held.end()
        };
        let own: Vec<InForce> = day
            .spans
            .iter()
            .filter(of_day)
            .map(|published| InForce {
                partial: day.partial,
                ..self.opened(published, wanted)
            })
            .collect();
        let files = match own.iter().any(|file| file.from <= *held.start()) {
            true => own,
            false => {
                let prior = self.prior(exchange, day.date, wanted);
                prior.into_iter().chain(own).collect()
            }
        };
        let (contracts, stocks) = (day.contract_elm.as_ref(), day.stock_elm.as_ref());
        Clearing {
            files,
            partial: day.partial,
            elm: open(day.date, wanted, contracts, stocks).map_err(refused),
            elm_files: [contracts, stocks]
                .into_iter()
                .flatten()
                .map(|file| elm_read(file, day.partial))
                .collect(),
        }
    }

    fn opened(&self, published: &Published, wanted: &BTreeSet<String>) -> InForce {
        let (from, table) = match published.stored.open(wanted) {
            Ok(opened) => {
                self.say_unkept(opened.unkept);
                let from = published.in_force(opened.table.created);
                (from, Ok(opened.table))
            }
            Err(refusal) => (published.earliest(), Err(refusal)),
        };
        InForce {
            name: published.stored.name.stem(),
            from,
            prior: false,
            partial: false,
            sha256: Some(published.stored.sha256.clone()),
            table,
        }
    }

    fn say_unkept(&self, unkept: Option<String>) {
        if let Some(reason) = unkept.filter(|_| !self.warned.replace(true)) {
            tracing::warn!(
                reason,
                "margin: a compact table could not be kept; the walk goes on from the parsed files"
            );
        }
    }

    fn prior(&self, exchange: Exchange, date: Date, wanted: &BTreeSet<String>) -> Vec<InForce> {
        let holds = |earlier| self.folder.holds(exchange, earlier);
        let Some(session) = previous_session(date, exchange, self.holidays, holds) else {
            return Vec::new();
        };
        let day = match self.folder.day(exchange, session) {
            Ok(day) => day,
            Err(file) => return vec![unread(file, true)],
        };
        let Some(day) = day else {
            return Vec::new();
        };
        let spans = day.spans.iter();
        spans
            .filter(|published| published.kind().is_settlement())
            .map(|published| InForce {
                prior: true,
                partial: day.partial,
                ..self.opened(published, wanted)
            })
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

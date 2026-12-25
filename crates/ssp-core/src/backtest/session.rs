use super::input::{LeftOut, RunError, RunInput};
use crate::archive::error::DayError;
use crate::archive::layout::{Underlying as Folder, list_chain_days};
use crate::calendar::days::IndexDay;
use crate::catalogue::object::Reason;
use crate::clock::unix_second;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::results::daily::DayStatus;
use crate::spec::document::{Document, Underlying};
use crate::spec::issue::{Code, Issue, Pointer};
use crate::spec::underlying::OPTIONS;
use crate::tables::{InstrumentKind, SessionRow, session_for};
use std::collections::{BTreeMap, BTreeSet};
use time::{Date, Time};

#[derive(Debug, Clone)]
pub struct RunDays {
    pub archived_dates: BTreeSet<Date>,
    pub dates: BTreeSet<Date>,
    pub days: BTreeMap<Date, IndexDay>,
    pub left_out: BTreeMap<Date, LeftOut>,
}

impl RunDays {
    pub fn run_dates(&self) -> Vec<Date> {
        let opened = self.dates.iter().copied();
        opened
            .filter(|date| !self.left_out.contains_key(date))
            .collect()
    }
}

pub(super) fn no_chain_file(name: &str) -> String {
    format!("INDICES/{name} has no file for the day")
}

pub fn run_days(input: &RunInput<'_>, underlying: Folder) -> Result<RunDays, RunError> {
    let fields = input.fields;
    let listing = list_chain_days(input.archive, None)
        .map_err(|error| RunError::Archive(error.to_string()))?;
    let in_range = |date: Date| fields.date_from <= date && date <= fields.date_to;
    let archived_dates: BTreeSet<Date> = listing.days.iter().map(|day| day.date).collect();
    let dates = archived_dates
        .iter()
        .copied()
        .filter(|date| in_range(*date))
        .collect();
    let days: BTreeMap<Date, IndexDay> = listing
        .days
        .into_iter()
        .filter(|day| day.underlying == underlying && in_range(day.date))
        .map(|files| (files.date, IndexDay::read(files)))
        .collect();
    let mut left_out = BTreeMap::new();
    for date in &dates {
        let reason = match days.get(date) {
            None => Some((DayStatus::NoData, no_chain_file(underlying.name()))),
            Some(day) if day.error().is_some_and(DayError::is_on_disk) => None,
            Some(day) => day.left_out(fields.include_untrusted_days),
        };
        if let Some((status, detail)) = reason {
            left_out.insert(*date, LeftOut::new(*date, status, detail));
        }
    }
    Ok(RunDays {
        archived_dates,
        dates,
        days,
        left_out,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayWindow {
    pub session: i64,
    pub special: bool,
    pub open: u64,
    pub close: u64,
    pub close_time: Time,
    pub start: u64,
    pub end: u64,
}

pub fn traded_underlying(document: &Document) -> Result<(Folder, Exchange), RunError> {
    match &document.underlying {
        Underlying::Index { name } => {
            let found = Folder::from_name(name).zip(exchange_of(UnderlyingKind::Index, name));
            found.ok_or_else(|| {
                let path = Pointer::root().key("underlying").key("name");
                let message = format!("{name} has no exchange classified for it");
                RunError::Invalid(vec![Issue::new(Code::Underlying, &path, message)])
            })
        }
        Underlying::Stock { symbol } => Err(RunError::Unsupported(format!(
            "a stock strategy ({symbol}) is built in B3 and B4"
        ))),
    }
}

pub fn exchange(document: &Document) -> Result<Exchange, RunError> {
    exchange_of(document.underlying.kind(), super::matrix::name(document))
        .ok_or_else(|| RunError::Unsupported("unclassified underlying".into()))
}

pub fn window(
    sessions: &[SessionRow],
    document: &Document,
    exchange: Exchange,
    date: Date,
    kind: InstrumentKind,
    expiry: Option<Date>,
) -> Result<DayWindow, RunError> {
    let segment = kind.segment();
    let Some(row) = session_for(sessions, exchange, kind, date) else {
        let message = format!(
            "no {} {} session is in force on {date}",
            exchange.name(),
            segment.name()
        );
        let reason = Reason::new("no_session", Some(OPTIONS), message)
            .with("exchange", exchange.name())
            .with("segment", segment.name())
            .with("date", date);
        return Err(RunError::NotBacktestable(vec![reason]));
    };
    let close_time = row.close_for(kind, expiry, date);
    let open = unix_second(date, row.open);
    let close = unix_second(date, close_time);
    let start = unix_second(date, document.session.start.0).max(open);
    let end = unix_second(date, document.session.end.0).min(close);
    Ok(DayWindow {
        session: row.id,
        special: row.is_special(),
        open,
        close,
        close_time,
        start,
        end: end.max(start),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/index_disk.rs"]
mod disk_tests;

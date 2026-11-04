use super::input::{LeftOut, RunError, RunInput};
use crate::archive::layout::{Underlying as Folder, list_chain_days};
use crate::calendar::days::IndexDay;
use crate::catalogue::object::Reason;
use crate::clock::unix_second;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::results::daily::DayStatus;
use crate::spec::document::{Document, Underlying};
use crate::spec::issue::{Code, Issue, Pointer};
use crate::spec::underlying::OPTIONS;
use crate::tables::{InstrumentKind, Segment, SessionRow, session_in_force};
use std::collections::{BTreeMap, BTreeSet};
use time::{Date, Time};

#[derive(Debug)]
pub struct RunDays {
    pub archived_dates: BTreeSet<Date>,
    pub dates: BTreeSet<Date>,
    pub days: BTreeMap<Date, IndexDay>,
    pub left_out: BTreeMap<Date, LeftOut>,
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
            None => Some((
                DayStatus::NoData,
                format!("INDICES/{} has no file for the day", underlying.name()),
            )),
            Some(day) => match day.error() {
                Some(error) => Some((DayStatus::NoData, error.to_string())),
                None if day.axis_untrusted() && !fields.include_untrusted_days => Some((
                    DayStatus::AxisUntrusted,
                    "a schema-1 day's strike axis is untrusted (row 28)".to_string(),
                )),
                None => None,
            },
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
    let kind = match document.underlying {
        Underlying::Index { .. } => UnderlyingKind::Index,
        Underlying::Stock { .. } => UnderlyingKind::Stock,
    };
    exchange_of(kind, super::matrix::name(document))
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
    let segment = match kind {
        InstrumentKind::Equity
        | InstrumentKind::EquityIntraday
        | InstrumentKind::EquityDelivery => Segment::Cm,
        _ => Segment::Fo,
    };
    let Some(row) = session_in_force(sessions, exchange, segment, date) else {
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
    let close_time = match row.expiring_index_close {
        Some(expiring)
            if matches!(
                kind,
                InstrumentKind::IndexOption | InstrumentKind::IndexFuture
            ) && expiry == Some(date) =>
        {
            expiring
        }
        _ => row.close,
    };
    let open = unix_second(date, row.open);
    let close = unix_second(date, close_time);
    let start = unix_second(date, document.session.start.0).max(open);
    let end = unix_second(date, document.session.end.0).min(close);
    Ok(DayWindow {
        session: row.id,
        open,
        close,
        close_time,
        start,
        end: end.max(start),
    })
}

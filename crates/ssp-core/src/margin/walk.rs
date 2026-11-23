use super::day::{Clearings, DayBook, Hours, MarginDay, Stay, last_second};
use super::files::Shelf;
use super::position::Position;
use super::sessions::sessions_to;
use super::unknown::Unknown;
use crate::clock::unix_second;
use crate::exchange::{Exchange, UnderlyingKind};
use crate::results::trades::Trade;
use crate::results::view::ViewDay;
use crate::span::folder::SpanFolder;
use crate::span::stored::OpenError;
use crate::tables::{HolidayRow, Segment, SessionRow, session_in_force};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

const DELIVERY_SESSIONS: usize = 4;

pub struct Given<'a> {
    pub trades: &'a [Trade],
    pub days: &'a [ViewDay],
    pub exchange: Exchange,
    pub sessions: &'a [SessionRow],
    pub holidays: &'a [HolidayRow],
    pub folder: &'a SpanFolder,
}

#[derive(Debug, thiserror::Error)]
pub enum MarginError {
    #[error("the walk was stopped before its last day")]
    Stopped,
    #[error("trade {0} names no contract")]
    Trade(u32),
    #[error(transparent)]
    Table(#[from] OpenError),
}

pub fn margin_days(
    given: &Given<'_>,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<Vec<MarginDay>, MarginError> {
    let positions = given
        .trades
        .iter()
        .map(|trade| Position::of(trade).ok_or(MarginError::Trade(trade.trade_id)))
        .collect::<Result<Vec<Position>, MarginError>>()?;
    let held = |date: Date| -> Vec<&Position> {
        positions
            .iter()
            .filter(|position| position.held_on(date))
            .collect()
    };
    let days: Vec<(Date, Vec<&Position>)> = given
        .days
        .iter()
        .filter(|day| day.kept || day.day.status.is_gap())
        .map(|day| (day.day.date, held(day.day.date)))
        .filter(|(_, held)| !held.is_empty())
        .collect();
    let total = days.len();
    let mut read = Vec::with_capacity(total);
    for (date, held) in days {
        if stop.load(Ordering::Relaxed) {
            return Err(MarginError::Stopped);
        }
        read.push(read_day(given, date, &held)?);
        progress(read.len(), total);
    }
    Ok(read)
}

fn read_day(given: &Given<'_>, date: Date, held: &[&Position]) -> Result<MarginDay, MarginError> {
    let Some(row) = session_in_force(given.sessions, given.exchange, Segment::Fo, date) else {
        return Ok(unread(date, Unknown::NoSession));
    };
    let stays: Vec<Stay<'_>> = held
        .iter()
        .map(|position| Stay::of(position, date, hours(row, date, position.kind)))
        .collect();
    let shelf = Shelf {
        folder: given.folder,
        holidays: given.holidays,
    };
    let until = last_second(&stays);
    let mut clearings = Clearings::new();
    for (exchange, wanted) in wanted(held) {
        clearings.insert(exchange, shelf.open(exchange, date, &wanted, until)?);
    }
    let delivered = held
        .iter()
        .any(|position| in_delivery_window(given, date, position));
    Ok(DayBook::new(date, stays, &clearings).finish(delivered))
}

fn hours(row: &SessionRow, date: Date, kind: UnderlyingKind) -> Hours {
    let close = match kind {
        UnderlyingKind::Index => row.expiring_index_close.unwrap_or(row.close),
        UnderlyingKind::Stock => row.close,
    };
    Hours {
        open: unix_second(date, row.open),
        close: unix_second(date, close),
    }
}

fn wanted(held: &[&Position]) -> BTreeMap<Exchange, BTreeSet<String>> {
    let mut wanted: BTreeMap<Exchange, BTreeSet<String>> = BTreeMap::new();
    for position in held.iter().filter(|position| position.contract.is_some()) {
        if let Some(exchange) = position.exchange() {
            let symbols = wanted.entry(exchange).or_default();
            symbols.insert(position.underlying.clone());
        }
    }
    wanted
}

fn in_delivery_window(given: &Given<'_>, date: Date, position: &Position) -> bool {
    let expiry = position.expiry().filter(|_| position.is_stock_derivative());
    expiry.is_some_and(|expiry| {
        sessions_to(expiry, date, given.exchange, given.holidays) <= DELIVERY_SESSIONS
    })
}

fn unread(date: Date, unknown: Unknown) -> MarginDay {
    MarginDay {
        date,
        span: None,
        elm: None,
        premium: None,
        m_t: None,
        peak_second: None,
        files: BTreeSet::new(),
        prior_eod: false,
        excludes_delivery_margin: false,
        unknown: BTreeSet::from([unknown]),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/in_force.rs"]
mod in_force;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/steps.rs"]
mod steps;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/unknowns.rs"]
mod unknowns;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/views.rs"]
mod views;

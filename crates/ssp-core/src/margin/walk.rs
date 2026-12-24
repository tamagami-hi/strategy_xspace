use super::day::{DayBook, Hours, MarginDay, Marks, Stay, held_between};
use super::files::Shelf;
use super::position::Position;
use super::sessions::sessions_to;
use super::unknown::Unknown;
use crate::clock::unix_second;
use crate::exchange::{Exchange, UnderlyingKind};
use crate::results::lost::LostDays;
use crate::results::trades::Trade;
use crate::results::view::ViewDay;
use crate::span::folder::SpanFolder;
use crate::tables::{HolidayRow, Segment, SessionRow, session_in_force};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

const DELIVERY_SESSIONS: usize = 4;

pub struct Given<'a> {
    pub trades: &'a [Trade],
    pub days: &'a [ViewDay],
    pub kind: UnderlyingKind,
    pub exchange: Exchange,
    pub sessions: &'a [SessionRow],
    pub holidays: &'a [HolidayRow],
    pub folder: &'a SpanFolder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Walked {
    pub days: Vec<MarginDay>,
    pub lost: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum MarginError {
    #[error("the walk was stopped before its last day")]
    Stopped,
    #[error("trade {0} names no contract")]
    Trade(u32),
    #[error("trade {trade} is of {found}, and the view of {view}")]
    Mixed {
        trade: u32,
        found: &'static str,
        view: &'static str,
    },
}

pub(super) struct Rows<'a> {
    pub(super) exchange: Exchange,
    pub(super) sessions: &'a [SessionRow],
    pub(super) holidays: &'a [HolidayRow],
    pub(super) folder: &'a SpanFolder,
}

impl Given<'_> {
    fn rows(&self) -> Rows<'_> {
        Rows {
            exchange: self.exchange,
            sessions: self.sessions,
            holidays: self.holidays,
            folder: self.folder,
        }
    }
}

pub(super) fn positions_of(
    trades: &[Trade],
    kind: UnderlyingKind,
) -> Result<Vec<Position>, MarginError> {
    trades
        .iter()
        .map(|trade| Position::of(trade, kind).ok_or(MarginError::Trade(trade.trade_id)))
        .collect()
}

pub fn margin_days(
    given: &Given<'_>,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<Walked, MarginError> {
    let positions = positions_of(given.trades, given.kind)?;
    let lost_days = LostDays::of(given.days.iter().map(|viewed| &viewed.day), given.trades);
    let left_unpriced = |position: &Position, date: Date| {
        position.leaving.is_none() && lost_days.unpriced_left_by(position.entry_date, date)
    };
    let held = |date: Date| -> Vec<&Position> {
        positions
            .iter()
            .filter(|position| position.held_on(date) && !left_unpriced(position, date))
            .collect()
    };
    let (lost, days): (Vec<_>, Vec<_>) = given
        .days
        .iter()
        .filter(|day| day.kept || day.day.status.is_gap())
        .map(|day| (day, held(day.day.date)))
        .filter(|(day, held)| !held.is_empty() || day.day.is_lost())
        .partition(|(day, _)| day.day.status.is_gap());
    of_one_exchange(given.exchange, &positions)?;
    let warned = Cell::new(false);
    let total = days.len();
    let mut read = Vec::with_capacity(total);
    for (day, held) in days {
        if stop.load(Ordering::Relaxed) {
            return Err(MarginError::Stopped);
        }
        read.push(read_day(given, day.day.date, &held, &warned));
        progress(read.len(), total);
    }
    Ok(Walked {
        days: read,
        lost: lost.len(),
    })
}

pub(super) fn of_one_exchange(view: Exchange, positions: &[Position]) -> Result<(), MarginError> {
    let found = |position: &Position| Some((position.trade, position.exchange()?));
    let mut found = positions.iter().filter_map(found);
    match found.find(|(_, exchange)| *exchange != view) {
        None => Ok(()),
        Some((trade, exchange)) => Err(MarginError::Mixed {
            trade,
            found: exchange.name(),
            view: view.name(),
        }),
    }
}

fn read_day(given: &Given<'_>, date: Date, held: &[&Position], warned: &Cell<bool>) -> MarginDay {
    let marks = Marks {
        carries_long_option: held
            .iter()
            .any(|position| position.is_long_option_carried_into(date)),
        excludes_delivery_margin: held
            .iter()
            .any(|position| in_delivery_window(&given.rows(), date, position)),
    };
    let read = on_day(&given.rows(), date, held, warned, |book| book.finish(marks));
    read.unwrap_or_else(|unknown| unread(date, marks, unknown))
}

pub(super) fn on_day<T>(
    rows: &Rows<'_>,
    date: Date,
    held: &[&Position],
    warned: &Cell<bool>,
    read: impl FnOnce(DayBook<'_>) -> T,
) -> Result<T, Unknown> {
    let row = session_in_force(rows.sessions, rows.exchange, Segment::Fo, date);
    let row = row.ok_or(Unknown::NoSession)?;
    let stays: Vec<Stay<'_>> = held
        .iter()
        .map(|position| Stay::of(position, date, hours(row, date, position)))
        .collect();
    let shelf = Shelf {
        folder: rows.folder,
        holidays: rows.holidays,
        warned,
    };
    let between = held_between(&stays);
    let wanted = wanted(held);
    let clearing = (!wanted.is_empty()).then(|| shelf.open(date, &wanted, between));
    Ok(read(DayBook::new(date, stays, clearing.as_ref())))
}

fn hours(row: &SessionRow, date: Date, position: &Position) -> Hours {
    let close = row.close_for(position.instrument(), position.expiry(), date);
    Hours {
        open: unix_second(date, row.open),
        close: unix_second(date, close),
    }
}

fn wanted(held: &[&Position]) -> BTreeSet<String> {
    held.iter()
        .filter(|position| position.contract.is_some() && position.exchange().is_some())
        .map(|position| position.underlying.clone())
        .collect()
}

pub(super) fn in_delivery_window(rows: &Rows<'_>, date: Date, position: &Position) -> bool {
    let expiry = position.expiry().filter(|_| position.is_stock_derivative());
    expiry.is_some_and(|expiry| {
        sessions_to(expiry, date, rows.exchange, rows.holidays) <= DELIVERY_SESSIONS
    })
}

fn unread(date: Date, marks: Marks, unknown: Unknown) -> MarginDay {
    MarginDay {
        date,
        span: None,
        elm: None,
        premium: None,
        m_t: None,
        peak_second: None,
        files: BTreeSet::new(),
        prior_eod: false,
        partial: false,
        carries_long_option: marks.carries_long_option,
        excludes_delivery_margin: marks.excludes_delivery_margin,
        unknown: BTreeSet::from([unknown]),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/clearing.rs"]
mod clearing;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/closes.rs"]
mod closes;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/in_force.rs"]
mod in_force;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/partial.rs"]
mod partial;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/steps.rs"]
mod steps;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/unkept.rs"]
mod unkept;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/unknowns.rs"]
mod unknowns;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/unreadable.rs"]
mod unreadable;
#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/views.rs"]
mod views;

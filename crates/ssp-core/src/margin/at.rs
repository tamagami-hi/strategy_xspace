use super::day::FileRead;
use super::position::Position;
use super::unknown::Unknown;
use super::walk::{MarginError, Rows, in_delivery_window, of_one_exchange, on_day, positions_of};
use crate::exchange::{Exchange, UnderlyingKind};
use crate::results::trades::Trade;
use crate::span::folder::SpanFolder;
use crate::tables::{HolidayRow, SessionRow};
use std::cell::Cell;
use std::collections::BTreeSet;
use time::Date;

pub struct Asked<'a> {
    pub trades: &'a [Trade],
    pub kind: UnderlyingKind,
    pub date: Date,
    pub second: u64,
    pub exchange: Exchange,
    pub sessions: &'a [SessionRow],
    pub holidays: &'a [HolidayRow],
    pub folder: &'a SpanFolder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarginAt {
    pub second: u64,
    pub span: Option<i64>,
    pub elm: Option<i64>,
    pub premium: Option<i64>,
    pub total: Option<i64>,
    pub next_second: Option<u64>,
    pub files: BTreeSet<FileRead>,
    pub prior_eod: bool,
    pub partial: bool,
    pub excludes_delivery_margin: bool,
    pub unknown: BTreeSet<Unknown>,
}

impl MarginAt {
    fn unread(second: u64, unknown: Unknown) -> Self {
        Self {
            second,
            span: None,
            elm: None,
            premium: None,
            total: None,
            next_second: None,
            files: BTreeSet::new(),
            prior_eod: false,
            partial: false,
            excludes_delivery_margin: false,
            unknown: BTreeSet::from([unknown]),
        }
    }
}

fn open_at(position: &Position, second: u64) -> bool {
    let left = position
        .leaving
        .is_some_and(|leaving| leaving.second <= second);
    position.entry_second <= second && !left
}

pub fn margin_at(asked: &Asked<'_>) -> Result<MarginAt, MarginError> {
    let positions = positions_of(asked.trades, asked.kind)?;
    of_one_exchange(asked.exchange, &positions)?;
    let held: Vec<&Position> = positions
        .iter()
        .filter(|position| position.held_on(asked.date))
        .collect();
    let rows = Rows {
        exchange: asked.exchange,
        sessions: asked.sessions,
        holidays: asked.holidays,
        folder: asked.folder,
    };
    let warned = Cell::new(false);
    let read = on_day(&rows, asked.date, &held, &warned, |book| {
        book.now(asked.second)
    });
    let read = read.unwrap_or_else(|unknown| MarginAt::unread(asked.second, unknown));
    let floor = held
        .iter()
        .filter(|position| open_at(position, asked.second))
        .any(|position| in_delivery_window(&rows, asked.date, position));
    Ok(MarginAt {
        excludes_delivery_margin: floor,
        ..read
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/at.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/stock_option.rs"]
mod stock_option_tests;

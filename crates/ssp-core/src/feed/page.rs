use super::FeedError;
use super::field::Field;
use super::series::{Asked, Level, Read, Row, Value};
use crate::archive::matrix::columns::DEPTH_LEVELS;
use std::mem::size_of;
use std::ops::ControlFlow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub timestamp_ms: u64,
    pub instrument: usize,
}

impl Position {
    pub fn parse(text: &str) -> Result<Self, FeedError> {
        let bad = || FeedError::BadRequest(format!("{text} is not a cursor"));
        let (timestamp_ms, instrument) = text.split_once('-').ok_or_else(bad)?;
        Ok(Self {
            timestamp_ms: timestamp_ms.parse().map_err(|_| bad())?,
            instrument: instrument.parse().map_err(|_| bad())?,
        })
    }

    pub fn cursor(self) -> String {
        format!("{}-{}", self.timestamp_ms, self.instrument)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub after: Option<Position>,
    pub rows: usize,
    pub bytes: usize,
}

impl Page {
    pub const WHOLE: Self = Self {
        after: None,
        rows: usize::MAX,
        bytes: usize::MAX,
    };

    fn is_full(&self, rows: usize, bytes: usize) -> bool {
        rows >= self.rows || bytes >= self.bytes
    }

    pub(super) fn resume_ms(&self) -> u64 {
        self.after.map_or(0, |after| after.timestamp_ms)
    }

    pub(super) fn cut(&self, rows: &mut Vec<Row>) -> bool {
        !self.split(rows).is_empty()
    }

    pub(super) fn split(&self, rows: &mut Vec<Row>) -> Vec<Row> {
        let mut held = 0usize;
        for (at, row) in rows.iter().enumerate() {
            if self.is_full(at, held) {
                return rows.split_off(at);
            }
            held = held.saturating_add(row.held_bytes());
        }
        Vec::new()
    }
}

pub fn whole_seconds(read: &mut Read) -> Option<Position> {
    read.next?;
    let last = read.rows.last()?.timestamp_ms;
    read.rows.retain(|row| row.timestamp_ms < last);
    read.rows.last().map(|row| Position {
        timestamp_ms: row.timestamp_ms,
        instrument: usize::MAX,
    })
}

impl Row {
    pub(super) fn position(&self) -> Position {
        Position {
            timestamp_ms: self.timestamp_ms,
            instrument: self.instrument,
        }
    }

    fn held_bytes(&self) -> usize {
        let levels: usize = self
            .values
            .iter()
            .map(|value| match value {
                Some(Value::Depth(levels)) => levels.len(),
                _ => 0,
            })
            .sum();
        size_of::<Self>()
            + self.values.len() * size_of::<Option<Value>>()
            + levels * size_of::<Level>()
    }
}

impl Asked {
    pub fn row_bytes(&self) -> usize {
        let depths = self.fields.iter().filter(|field| **field == Field::Depth);
        size_of::<Row>()
            + self.fields.len() * size_of::<Option<Value>>()
            + depths.count() * DEPTH_LEVELS * size_of::<Level>()
    }
}

pub(super) struct Filling<'a> {
    page: Page,
    members: &'a [usize],
    rows: Vec<Row>,
    held: usize,
    stopped: bool,
}

impl<'a> Filling<'a> {
    pub(super) fn new(page: Page, members: &'a [usize]) -> Self {
        Self {
            page,
            members,
            rows: Vec::new(),
            held: 0,
            stopped: false,
        }
    }

    pub(super) fn take(&mut self, mut row: Row) -> ControlFlow<()> {
        row.instrument = self.members[row.instrument];
        self.keep(row)
    }

    pub(super) fn after(&self) -> Option<Position> {
        self.page.after
    }

    pub(super) fn skip_through(&mut self, after: Option<Position>) {
        self.page.after = after;
    }

    pub(super) fn keep(&mut self, row: Row) -> ControlFlow<()> {
        if self.page.after.is_some_and(|after| row.position() <= after) {
            return ControlFlow::Continue(());
        }
        self.stopped = self.page.is_full(self.rows.len(), self.held);
        self.held = self.held.saturating_add(row.held_bytes());
        self.rows.push(row);
        if self.stopped {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    pub(super) fn finish(self) -> (Vec<Row>, bool) {
        (self.rows, self.stopped)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/page.rs"]
mod tests;

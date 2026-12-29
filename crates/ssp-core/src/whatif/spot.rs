use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::candles::read::CandleDay;
use crate::clock::unix_second;
use crate::sim::settle::ProxyKind;
use crate::tables::{Segment, SessionRow, session_in_force};
use crate::whatif::clock::SLOT;
use crate::whatif::days::Index;
use std::collections::BTreeMap;
use time::macros::time;
use time::{Date, Time};

pub const MINUTE: u64 = 60;
const AUCTION_ENDS: Time = time!(15:30);
const SHORTEST_HALT: u64 = 15 * MINUTE;
const MILLIS: u64 = 1000;
const PAISE: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hours {
    pub open: u64,
    pub close: u64,
}

impl Hours {
    pub fn of(sessions: &[SessionRow], index: Index, date: Date) -> Option<Self> {
        let row = session_in_force(sessions, index.exchange(), Segment::Cm, date)?;
        Some(Self {
            open: unix_second(date, row.open),
            close: unix_second(date, row.close),
        })
    }

    pub fn auction_ends(self, date: Date) -> Option<u64> {
        let ends = holds_an_auction(date).then(|| unix_second(date, AUCTION_ENDS));
        ends.filter(|ends| *ends > self.close)
    }

    pub fn are_mostly_held(self, minutes: &Minutes) -> bool {
        let held = minutes.within(self.open, self.close).count() as u64;
        2 * held * MINUTE >= self.close - self.open
    }

    pub fn last_word(self, minutes: &Minutes) -> Option<(u64, f64)> {
        let near_the_close = |(second, _): &(u64, f64)| second + SLOT > self.close;
        let last = minutes.last().filter(near_the_close)?;
        self.are_mostly_held(minutes).then_some(last)
    }

    pub fn last_index(self, date: Date, minutes: &Minutes) -> Option<f64> {
        let (second, index) = self.last_word(minutes)?;
        let auction = self.auction_ends(date);
        auction.is_none_or(|ends| second >= ends).then_some(index)
    }

    pub fn hold_a_standstill(self, minutes: &Minutes) -> bool {
        let (mut since, mut level) = (self.open, f64::NAN);
        let closes = minutes.within(self.open, self.close);
        closes
            .chain([(self.close, f64::NAN)])
            .any(|(second, price)| {
                let stood = second - since;
                if price != level {
                    (since, level) = (second, price);
                }
                stood >= SHORTEST_HALT
            })
    }
}

pub fn holds_an_auction(date: Date) -> bool {
    ProxyKind::on(date) == ProxyKind::LastSpot
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Minutes {
    opens: BTreeMap<u64, f64>,
    closes: BTreeMap<u64, f64>,
}

impl Minutes {
    pub fn of_candles(day: &CandleDay) -> Self {
        Self::of_one(day, 0)
    }

    pub fn of_one(day: &CandleDay, cell: usize) -> Self {
        let frames = day.reading.frames.iter();
        let cells = frames.filter_map(|frame| Some((frame.timestamp_ms, *frame.cells.get(cell)?)));
        Self::of_cells(cells)
    }

    pub fn of_chain(frames: &[ChainFrame]) -> Self {
        Self::of_cells(frames.iter().map(|frame| (frame.timestamp_ms, frame.spot)))
    }

    fn of_cells(cells: impl Iterator<Item = (u64, Cell)>) -> Self {
        let mut minutes = Self::default();
        for (stamp, cell) in cells {
            let start = stamp / MILLIS;
            if let Some(open) = cell.open().filter(|paise| *paise > 0) {
                minutes.opens.insert(start, open as f64 / PAISE);
            }
            if let Some(close) = cell.close().filter(|paise| *paise > 0) {
                minutes.closes.insert(start + MINUTE, close as f64 / PAISE);
            }
        }
        minutes
    }

    pub fn of_closes(closes: impl IntoIterator<Item = (u64, f64)>) -> Self {
        Self {
            opens: BTreeMap::new(),
            closes: closes.into_iter().collect(),
        }
    }

    pub fn opening(mut self, opened: Option<(u64, f64)>) -> Self {
        self.opens.extend(opened);
        self
    }

    #[cfg(test)]
    pub(crate) fn made(
        opens: impl IntoIterator<Item = (u64, f64)>,
        closes: impl IntoIterator<Item = (u64, f64)>,
    ) -> Self {
        Self {
            opens: opens.into_iter().collect(),
            closes: closes.into_iter().collect(),
        }
    }

    pub fn opened(&self, second: u64) -> Option<f64> {
        self.opens.get(&second).copied()
    }

    pub fn at(&self, second: u64) -> Option<f64> {
        self.closes.get(&second).copied()
    }

    pub fn last(&self) -> Option<(u64, f64)> {
        let (second, price) = self.closes.last_key_value()?;
        Some((*second, *price))
    }

    pub fn within(&self, after: u64, to: u64) -> impl Iterator<Item = (u64, f64)> + Clone + '_ {
        self.closes
            .range(after + 1..=to.max(after + 1))
            .filter(move |(second, _)| **second <= to)
            .map(|(second, price)| (*second, *price))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/spot.rs"]
pub(crate) mod tests;

use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::header::MAX_FUTURES;
use crate::candles::minutes::Traded;
use crate::candles::stock_matrix::{Minutes, StockMinutes};
use crate::view::vwap::{Bar, Stamp, bar_stamps};
use time::Date;

const MILLIS: u64 = 1_000;
const MINUTE: u64 = 60;
const FUTURE_LEGS: [Leg; MAX_FUTURES] = [Leg::FutCurrent, Leg::FutMid, Leg::FutFar];

type Closed = Vec<(u64, Traded)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockLeg {
    Leg(Leg),
    Expiry(Date),
}

#[derive(Debug, Clone, PartialEq)]
pub struct StockTraded {
    symbol: String,
    equity: Option<Closed>,
    futures: Vec<(Date, Closed)>,
    unread: Option<String>,
}

impl StockTraded {
    pub fn of(symbol: &str, minutes: &StockMinutes) -> Self {
        Self {
            symbol: symbol.to_string(),
            equity: minutes.equity.as_ref().map(closed),
            futures: minutes
                .futures
                .iter()
                .take(MAX_FUTURES)
                .map(|(expiry, minutes)| (*expiry, closed(minutes)))
                .collect(),
            unread: None,
        }
    }

    pub fn with_equity(self, minutes: &Minutes) -> Self {
        Self {
            equity: Some(closed(minutes)),
            ..self
        }
    }

    pub fn with_unread(self, why: String) -> Self {
        Self {
            unread: Some(why),
            ..self
        }
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    pub fn unread(&self) -> Option<&str> {
        self.unread.as_deref()
    }

    pub fn heap_bytes(&self) -> usize {
        let held = self.equity.iter().map(Vec::capacity).sum::<usize>()
            + self
                .futures
                .iter()
                .map(|(_, minutes)| minutes.capacity())
                .sum::<usize>();
        self.symbol.capacity()
            + self.unread.as_ref().map_or(0, String::capacity)
            + held * size_of::<(u64, Traded)>()
            + self.futures.capacity() * size_of::<(Date, Closed)>()
    }

    fn closed(&self, symbol: &str, pick: StockLeg) -> Option<&Closed> {
        if symbol != self.symbol {
            return None;
        }
        let future = |at: usize| self.futures.get(at).map(|(_, minutes)| minutes);
        match pick {
            StockLeg::Leg(Leg::Spot) => self.equity.as_ref(),
            StockLeg::Leg(leg) => future(FUTURE_LEGS.iter().position(|slot| *slot == leg)?),
            StockLeg::Expiry(expiry) => self
                .futures
                .iter()
                .find(|(held, _)| *held == expiry)
                .map(|(_, minutes)| minutes),
        }
    }

    pub fn volumes(&self, symbol: &str, pick: StockLeg) -> Option<Vec<(u64, Option<u64>)>> {
        let minutes = self.closed(symbol, pick)?;
        Some(
            minutes
                .iter()
                .map(|(end, leg)| (*end, leg.volume))
                .collect(),
        )
    }

    pub fn stamps(&self, symbol: &str, pick: StockLeg) -> Option<Vec<Stamp>> {
        let minutes = self.closed(symbol, pick)?;
        Some(bar_stamps(minutes.iter().map(|(end, leg)| Bar {
            end: *end,
            price: leg.close,
            weight: leg.volume.unwrap_or_default(),
        })))
    }
}

fn closed(minutes: &Minutes) -> Closed {
    minutes
        .iter()
        .map(|(start_ms, cell)| (start_ms / MILLIS + MINUTE, Traded::of(cell)))
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/stock_traded.rs"]
mod tests;

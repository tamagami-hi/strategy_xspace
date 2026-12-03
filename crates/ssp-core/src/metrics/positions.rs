use super::joint::{Joined, RunFiles, joint};
use crate::results::fills::Fill;
use crate::results::positions::Position;
use crate::results::trades::Trade;
use crate::results::view::ViewTrade;
use crate::spec::document::{Books as BookKind, Document, Entry, Leg};
use std::collections::BTreeMap;

const MS_PER_SECOND: i64 = 1_000;
pub const LOTS_DIFFER: &str =
    "a position's legs opened different lots, and how many lots such a position counts is open";
pub const LOTS_UNFILLED: &str =
    "a position's opening fill is not among the run's fills, so its lots are not known";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Books {
    of_leg: Vec<u16>,
}

impl Books {
    pub fn one() -> Self {
        Self::default()
    }

    pub fn of(document: &Document) -> Self {
        let Entry::ConditionSides {
            books: BookKind::PerSide,
            sides,
            ..
        } = &document.entry
        else {
            return Self::one();
        };
        let side_of = |id: &str| {
            sides
                .iter()
                .position(|side| side.open.iter().any(|open| open == id))
        };
        let legs: Vec<&Leg> = document.every_leg().collect();
        let mut of_leg: Vec<Option<usize>> = legs.iter().map(|leg| side_of(&leg.id)).collect();
        while let Some((lazy, side)) = next_named(document, &legs, &of_leg) {
            of_leg[lazy] = Some(side);
        }
        let book = |side: Option<usize>| side.and_then(|side| u16::try_from(side).ok());
        Self {
            of_leg: of_leg
                .into_iter()
                .map(|side| book(side).unwrap_or(0))
                .collect(),
        }
    }

    pub fn of_leg(&self, leg: u16) -> u16 {
        self.of_leg.get(usize::from(leg)).copied().unwrap_or(0)
    }
}

fn next_named(
    document: &Document,
    legs: &[&Leg],
    of_leg: &[Option<usize>],
) -> Option<(usize, usize)> {
    legs.iter().enumerate().find_map(|(index, leg)| {
        let side = of_leg[index]?;
        let named = leg
            .on_stop_loss
            .open_lazy
            .iter()
            .chain(&leg.on_target.open_lazy);
        named
            .filter_map(|name| document.lazy_index(name))
            .find(|lazy| of_leg.get(*lazy).is_some_and(Option::is_none))
            .map(|lazy| (lazy, side))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unjoined {
    pub reason: &'static str,
    pub positions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Positions {
    pub rows: Vec<Position>,
    pub legs: usize,
    pub lots: Result<i64, &'static str>,
    pub unjoined: Option<Unjoined>,
}

struct Holding {
    book: u16,
    last_entry: i64,
    until: Option<i64>,
    date: time::Date,
}

impl Holding {
    fn takes(&self, book: u16, trade: &Trade) -> bool {
        let held = match self.until {
            Some(until) => trade.entry_ts < until,
            None => trade.entry_date == self.date,
        };
        self.book == book && (trade.entry_ts == self.last_entry || held)
    }
}

pub fn grouped(trades: &[ViewTrade], books: &Books) -> Vec<Vec<usize>> {
    let key = |index: &usize| {
        let trade = &trades[*index].trade;
        (books.of_leg(trade.leg), trade.entry_ts, trade.trade_id)
    };
    let mut order: Vec<usize> = (0..trades.len()).collect();
    order.sort_by_key(key);
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut holding: Option<Holding> = None;
    for index in order {
        let trade = &trades[index].trade;
        let book = books.of_leg(trade.leg);
        let ends = trade.exit_ts;
        match (holding.as_mut(), groups.last_mut()) {
            (Some(held), Some(group)) if held.takes(book, trade) => {
                group.push(index);
                held.last_entry = trade.entry_ts;
                held.until = held.until.zip(ends).map(|(until, ends)| until.max(ends));
            }
            _ => {
                groups.push(vec![index]);
                holding = Some(Holding {
                    book,
                    last_entry: trade.entry_ts,
                    until: ends,
                    date: trade.entry_date,
                });
            }
        }
    }
    groups.sort_by_key(|group| {
        let first = &trades[group[0]].trade;
        (first.entry_ts, books.of_leg(first.leg), first.trade_id)
    });
    groups
}

pub fn numbered(trades: &[ViewTrade], books: &Books) -> Vec<u32> {
    let mut of_trade = vec![0; trades.len()];
    for (place, group) in grouped(trades, books).iter().enumerate() {
        for index in group {
            of_trade[*index] = place as u32 + 1;
        }
    }
    of_trade
}

pub fn positions(trades: &[ViewTrade], books: &Books, files: &RunFiles<'_>) -> Positions {
    let groups = grouped(trades, books);
    let fills: BTreeMap<u32, &Fill> = files
        .fills
        .iter()
        .map(|fill| (fill.fill_id, fill))
        .collect();
    let joined = Joined::of(files);
    let mut unjoined: Option<Unjoined> = None;
    let mut rows = Vec::with_capacity(groups.len());
    for (place, group) in groups.iter().enumerate() {
        let legs: Vec<&ViewTrade> = group.iter().map(|index| &trades[*index]).collect();
        let (row, gap) = position_of(place as u32 + 1, books, &legs, &joined);
        if let Some(reason) = gap {
            let seen = unjoined.map_or(0, |found| found.positions);
            let first = unjoined.map_or(reason, |found| found.reason);
            unjoined = Some(Unjoined {
                reason: first,
                positions: seen + 1,
            });
        }
        rows.push(row);
    }
    let lots = groups
        .iter()
        .map(|group| lots_of(group.iter().map(|index| &trades[*index].trade), &fills))
        .try_fold(0i64, |total, lots| Ok(total.saturating_add(lots?)));
    Positions {
        rows,
        legs: trades.len(),
        lots,
        unjoined,
    }
}

fn lots_of<'a>(
    legs: impl Iterator<Item = &'a Trade>,
    fills: &BTreeMap<u32, &Fill>,
) -> Result<i64, &'static str> {
    let opened: Option<Vec<i32>> = legs
        .map(|trade| fills.get(&trade.entry_fill_id).map(|fill| fill.lots))
        .collect();
    let opened = opened.ok_or(LOTS_UNFILLED)?;
    let first = *opened.first().ok_or(LOTS_UNFILLED)?;
    let same = opened.iter().all(|lots| *lots == first);
    same.then_some(i64::from(first)).ok_or(LOTS_DIFFER)
}

fn sum<T: Copy + Default, I: Iterator<Item = Option<T>>>(
    parts: I,
    add: fn(T, T) -> Option<T>,
) -> Option<T> {
    parts
        .into_iter()
        .try_fold(T::default(), |total, part| add(total, part?))
}

fn position_of(
    position: u32,
    books: &Books,
    legs: &[&ViewTrade],
    joined: &Joined<'_>,
) -> (Position, Option<&'static str>) {
    let mut trades: Vec<&Trade> = legs.iter().map(|viewed| &viewed.trade).collect();
    trades.sort_by_key(|trade| (trade.entry_ts, trade.trade_id));
    let first = trades[0];
    let exit_ts: Option<i64> = trades
        .iter()
        .map(|trade| trade.exit_ts)
        .try_fold(i64::MIN, |last, exit| Some(last.max(exit?)));
    let (excursion, gap) = match trades.as_slice() {
        [only] => (Some((only.mae, only.mfe)), None),
        _ => match joint(&trades, joined) {
            Ok(found) => (Some(found), None),
            Err(reason) => (None, Some(reason)),
        },
    };
    let holding_seconds = match trades.as_slice() {
        [only] => only.holding_seconds,
        _ => exit_ts.and_then(|exit| i32::try_from((exit - first.entry_ts) / MS_PER_SECOND).ok()),
    };
    let row = Position {
        position,
        book: books.of_leg(first.leg),
        legs: u16::try_from(trades.len()).unwrap_or(u16::MAX),
        entry_ts: first.entry_ts,
        exit_ts,
        entry_date: first.entry_date,
        dte: first.dte,
        gross_pnl: sum(trades.iter().map(|trade| trade.gross_pnl), i64::checked_add),
        spread_slippage: sum(
            trades.iter().map(|trade| trade.spread_slippage),
            i64::checked_add,
        ),
        charges: sum(trades.iter().map(|trade| trade.charges), i128::checked_add),
        pct_slippage: sum(
            legs.iter().map(|viewed| viewed.pct_slippage),
            i128::checked_add,
        ),
        net_pnl: sum(trades.iter().map(|trade| trade.net_pnl), i128::checked_add),
        mae: excursion.map(|(mae, _)| mae),
        mfe: excursion.map(|(_, mfe)| mfe),
        holding_seconds,
    };
    (row, gap)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/positions.rs"]
mod tests;

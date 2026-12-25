use super::day::{DayRun, DaySetup, Start};
use super::input::RunError;
use super::unmarked::Marks;
use super::vix::VixDay;
use crate::clock::unix_second;
use crate::results::events::Event;
use crate::results::trades::Trade;
use crate::sim::carry::Carried;
use crate::spec::document::StrategyType;
use crate::spec::strategy::Strategy;
use crate::view::Holds;
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Arc;
use time::{Date, Time};

#[derive(Debug)]
pub(super) struct Holding<'a> {
    pub(super) book: Carried,
    pub(super) strategy: Strategy<'a>,
    pub(super) marks: Marks,
}

impl Holding<'_> {
    pub(super) fn gap(&mut self, date: Date) -> Event {
        if self.book.has_positions() {
            self.marks = std::mem::take(&mut self.marks).past(date);
        }
        Event {
            ts: (unix_second(date, Time::MIDNIGHT) * 1000) as i64,
            date,
            kind: "holding_gap".to_string(),
            leg: None,
            key: None,
            detail:
                json!({ "positions_held": self.book.has_positions(), "unknown": "missing_session" })
                    .to_string(),
        }
    }

    pub(super) fn end_gap(
        &mut self,
        underlying: &str,
        date: Date,
        first_trade: u32,
    ) -> (Vec<Trade>, Vec<Event>) {
        self.book.unclosed(
            underlying,
            date,
            unix_second(date, Time::MIDNIGHT),
            first_trade,
        )
    }
}

impl<'a, D: Holds + Clone> DayRun<'a, D> {
    pub fn open_with_days(
        setup: &DaySetup<'a>,
        day: D,
        vix: VixDay,
        start: Start,
        dates: Arc<BTreeSet<Date>>,
    ) -> Result<Self, RunError> {
        Self::open_carried(setup, day, vix, start, dates, None)
    }

    pub(super) fn open_carried(
        setup: &DaySetup<'a>,
        day: D,
        vix: VixDay,
        start: Start,
        dates: Arc<BTreeSet<Date>>,
        held: Option<Holding<'a>>,
    ) -> Result<Self, RunError> {
        let mut opened = Self::open(setup, day, vix, start)?;
        if setup.document.strategy_type == StrategyType::Intraday {
            return Ok(opened);
        }
        opened.realised_before = Some(0);
        match held {
            Some(held) if held.book.is_across_a_split() => {
                opened.sim = opened.sim.resume(held.book, held.marks.known());
                opened.sim.begin_cycle();
                opened.strategy = opened.strategy.with_holding_days(dates);
            }
            Some(held) => {
                opened.sim = opened.sim.resume(held.book, held.marks.known());
                opened.marks = held.marks;
                opened.strategy = held.strategy.resume_day(opened.strategy, &mut opened.sim);
            }
            None => opened.strategy = opened.strategy.with_holding_days(dates),
        }
        Ok(opened)
    }
}

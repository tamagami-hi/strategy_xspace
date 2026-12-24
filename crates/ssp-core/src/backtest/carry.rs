use super::day::{DayRun, DaySetup, Start};
use super::input::RunError;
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
    pub(super) marked: Option<i64>,
    pub(super) drawn: Drawn,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Drawn {
    pub(super) before: i64,
    pub(super) equity: i64,
}

impl Drawn {
    pub(super) fn resumed(self, day_base: Option<i64>) -> Self {
        let before = day_base.and_then(|base| self.equity.checked_sub(base));
        Self {
            before: before.unwrap_or(self.before),
            ..self
        }
    }

    pub(super) fn ended(self, equity: Option<i64>) -> Self {
        let equity = equity.and_then(|equity| self.before.checked_add(equity));
        Self {
            equity: equity.unwrap_or(self.equity),
            ..self
        }
    }
}

impl Holding<'_> {
    pub(super) fn gap(&mut self, date: Date) -> Event {
        if self.book.has_positions() {
            self.marked = None;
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
    pub(super) fn drawn_from(&self) -> Option<i64> {
        match self.drawn {
            Some(drawn) => Some(drawn.resumed(self.sim.day_base()).before),
            None => self.realised_before,
        }
    }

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
        match held {
            Some(held) => {
                opened.sim = opened.sim.resume(held.book, held.marked);
                opened.strategy = held.strategy.resume_day(opened.strategy, &mut opened.sim);
                opened.drawn = Some(held.drawn);
            }
            None => {
                opened.strategy = opened.strategy.with_holding_days(dates);
                opened.drawn = Some(Drawn::default());
            }
        }
        Ok(opened)
    }
}

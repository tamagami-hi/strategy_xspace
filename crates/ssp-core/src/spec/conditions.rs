use super::document::{Entry, OnUnresolvedLeg};
use super::expressions::{Condition, Expressions};
use super::run_market::RunMarket;
use super::strategy::{EntrySeconds, Moment, Strategy};
use crate::clock::{Opens, unix_second};
use crate::expr::{DayRange, Source, Value};
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::view::series::PriceSeries;
use crate::view::{Holds, View};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{Arc, MutexGuard};
use time::{Date, Time};

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ConditionDay {
    holds: bool,
    held_before: bool,
    entries: u32,
    exit: Option<usize>,
}

struct Reading<'s, 'a, 'r, 'm, D> {
    strategy: &'s Strategy<'a>,
    view: &'s View<'r, D>,
    sim: &'s Sim<'m>,
    now: Moment,
    previous: &'s BTreeMap<Source, DayRange>,
    named_vix: &'s [(String, crate::backtest::vix::VixDay)],
}

impl<D: Holds> Reading<'_, '_, '_, '_, D> {
    fn step(&self, condition: &mut Condition) -> Value {
        let market = RunMarket {
            strategy: self.strategy,
            view: self.view,
            sim: self.sim,
            now: self.now,
            tracks: &condition.tracks,
            previous: self.previous,
            named_vix: self.named_vix,
        };
        condition.evaluator.step(&market, self.now.second)
    }
}

impl Strategy<'_> {
    fn expressions(&self) -> Option<MutexGuard<'_, Expressions>> {
        let day = self.rules.expressions?;
        Some(
            day.state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()),
        )
    }

    pub fn open_expressions<D: Holds>(&mut self, view: &mut View<'_, D>) {
        let (document, close) = (self.rules.document, self.rules.session_close);
        if let Some(mut expressions) = self.expressions() {
            expressions.open_day(view, document, close);
        }
    }

    pub fn warm_expressions<S: Opens>(
        &mut self,
        source: &S,
        dates: Vec<Date>,
        view: &mut View<'_, Arc<S::Day>>,
        close: impl FnMut(Date, &PriceSeries) -> Option<Time>,
    ) where
        Arc<S::Day>: Holds,
    {
        let (document, today) = (self.rules.document, self.rules.session_close);
        if let Some(mut expressions) = self.expressions() {
            expressions.warm(source, dates, view, document, today, close);
        }
    }

    fn read<D: Holds>(&self, view: &View<'_, D>, sim: &Sim<'_>, now: Moment) -> ConditionDay {
        let mut day = self.condition_day;
        let Some(mut expressions) = self.expressions() else {
            return day;
        };
        let Expressions {
            entry,
            exits,
            previous,
            named_vix,
            ..
        } = &mut *expressions;
        let reading = Reading {
            strategy: self,
            view,
            sim,
            now,
            previous,
            named_vix,
        };
        if let Some(entry) = entry {
            day.holds = reading.step(entry).is_true();
        }
        day.exit = None;
        for (index, exit) in exits.iter_mut().enumerate() {
            if reading.step(exit).is_true() && day.exit.is_none() {
                day.exit = Some(index);
            }
        }
        day
    }

    pub(super) fn evaluate<D: Holds>(&mut self, view: &View<'_, D>, sim: &Sim<'_>, now: Moment) {
        self.condition_day = self.read(view, sim, now);
    }

    pub(super) fn exit_conditions<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let Some(index) = self.condition_day.exit else {
            return;
        };
        if sim.positions().is_empty() {
            return;
        }
        sim.square_off(view, now.second, FillReason::Signal);
        self.event(
            now.second,
            "exit_condition",
            None,
            json!({ "index": index }),
        );
    }

    fn flat(&self, sim: &Sim<'_>) -> bool {
        let legs = self.rules.document.legs.len() as u16;
        (0..legs).all(|leg| sim.position(leg).is_none() && !sim.has_pending(leg))
    }

    pub(super) fn condition_entry<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let document = self.rules.document;
        let (Entry::Condition { max_entries, .. }, EntrySeconds::Between(start, end)) =
            (&document.entry, self.entry)
        else {
            return;
        };
        let t = now.second;
        if t < start {
            return;
        }
        if !self.started {
            self.started = true;
            if t > end {
                self.missed();
                return;
            }
        }
        let day = self.condition_day;
        self.condition_day.held_before = day.holds;
        let allowed = max_entries.literal().is_some_and(|most| day.entries < most);
        if t > end || !day.holds || day.held_before || !allowed || !self.flat(sim) {
            return;
        }
        let every: Vec<usize> = (0..document.legs.len()).collect();
        let found = self.resolve_legs(view, t, &every);
        if found.is_empty() && document.on_unresolved_leg == OnUnresolvedLeg::SkipDay {
            self.close_all();
            return;
        }
        self.condition_day.entries += 1;
        for (index, found) in found {
            let leg = &document.legs[index];
            self.adopt(index, found, t);
            self.open(view, sim, now, index, FillReason::Entry, leg.action);
        }
    }

    pub(super) fn close_expressions<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
    ) {
        if self.rules.expressions.is_none() {
            return;
        }
        let close = unix_second(self.rules.date, self.rules.session_close);
        view.advance(close);
        let last = Moment {
            second: close,
            ..now
        };
        self.condition_day = self.read(view, sim, last);
        if let Some(mut expressions) = self.expressions() {
            expressions.end_day(view);
        }
    }
}

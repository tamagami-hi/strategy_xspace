use super::document::{Entry, LegLevel, OnUnresolvedLeg};
use super::expressions::{Condition, Expressions};
use super::levels::Bound;
use super::regimes::regime_labels;
use super::run_market::RunMarket;
use super::strategy::{EntrySeconds, Moment, Strategy};
use super::values::ParamOr;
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

#[derive(Debug, Clone, Default)]
pub(super) struct ConditionDay {
    held: Vec<bool>,
    before: Vec<bool>,
    pub(super) entries: u32,
    side: Option<usize>,
    pub(super) exit: Option<usize>,
    pub(super) entered_at: Option<u64>,
    pub(super) momentum: Option<(u64, i64, i64)>,
}

impl ConditionDay {
    pub(super) fn next_day(&self) -> Self {
        Self {
            side: self.side,
            ..Self::default()
        }
    }

    pub(super) fn rising(&self) -> impl Iterator<Item = usize> + '_ {
        let before = |side: usize| self.before.get(side).copied().unwrap_or(false);
        (0..self.held.len()).filter(move |side| self.held[*side] && !before(*side))
    }

    pub(super) fn entered(&self, second: u64) -> Option<usize> {
        self.side.filter(|_| self.entered_at == Some(second))
    }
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
    pub(super) fn expressions(&self) -> Option<MutexGuard<'_, Expressions>> {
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

    fn read<D: Holds>(
        &self,
        view: &View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
        day: &mut ConditionDay,
    ) {
        let Some(mut expressions) = self.expressions() else {
            return;
        };
        let Expressions {
            entries,
            exits,
            levels,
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
        std::mem::swap(&mut day.held, &mut day.before);
        day.held.clear();
        day.held.extend(
            entries
                .iter_mut()
                .map(|entry| reading.step(entry).is_true()),
        );
        day.exit = None;
        for (index, exit) in exits.iter_mut().enumerate() {
            if reading.step(exit).is_true() && day.exit.is_none() {
                day.exit = Some(index);
            }
        }
        for level in levels {
            let value = reading.step(&mut level.condition).number();
            level.paise = value.map(|paise| paise.round() as i64);
        }
    }

    pub(super) fn evaluate<D: Holds>(&mut self, view: &View<'_, D>, sim: &Sim<'_>, now: Moment) {
        let mut day = std::mem::take(&mut self.condition_day);
        self.read(view, sim, now, &mut day);
        self.condition_day = day;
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

    pub(super) fn opened_by(&self, side: usize) -> Vec<usize> {
        let document = self.rules.document;
        match &document.entry {
            Entry::ConditionSides { sides, .. } => sides.get(side).map_or_else(Vec::new, |side| {
                let at = |id: &String| document.legs.iter().position(|leg| leg.id == *id);
                side.open.iter().filter_map(at).collect()
            }),
            _ => (0..document.legs.len()).collect(),
        }
    }

    pub(super) fn book_legs(&self) -> Vec<usize> {
        match (&self.rules.document.entry, self.condition_day.side) {
            (Entry::ConditionSides { .. }, side) => {
                side.map_or_else(Vec::new, |side| self.opened_by(side))
            }
            _ => (0..self.rules.document.legs.len()).collect(),
        }
    }

    pub(super) fn flat(&self, sim: &Sim<'_>, opening: &[usize]) -> bool {
        let document = self.rules.document;
        let sides = matches!(document.entry, Entry::ConditionSides { .. });
        let legs = if sides {
            document.every_leg().count()
        } else {
            document.legs.len()
        };
        let idle = |leg: usize| sim.position(leg as u16).is_none() && !sim.has_pending(leg as u16);
        let waiting = |leg: usize| !opening.contains(&leg) && self.legs[leg].armed.is_some();
        (0..legs).all(idle) && !(sides && (0..legs).any(waiting))
    }

    pub(super) fn condition_entry<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let document = self.rules.document;
        let most = match &document.entry {
            Entry::Condition { max_entries, .. } | Entry::ConditionSides { max_entries, .. } => {
                max_entries.literal()
            }
            _ => return,
        };
        let EntrySeconds::Between(start, end) = self.entry else {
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
        let allowed = most.is_some_and(|most| self.condition_day.entries < most);
        if t > end || !allowed {
            return;
        }
        let rising: Vec<usize> = self.condition_day.rising().collect();
        let first = rising
            .into_iter()
            .map(|side| (side, self.opened_by(side)))
            .find(|(_, opening)| self.flat(sim, opening));
        let Some((side, opening)) = first else {
            return;
        };
        let found = self.resolve_legs(view, t, &opening);
        if found.is_empty() && document.on_unresolved_leg == OnUnresolvedLeg::SkipDay {
            self.close_all();
            return;
        }
        self.condition_day.entries += 1;
        self.condition_day.side = Some(side);
        self.condition_day.entered_at = Some(t);
        for (index, found) in found {
            let leg = &document.legs[index];
            self.legs[index].armed = None;
            self.adopt(index, found, t);
            self.open(view, sim, now, index, FillReason::Entry, leg.action);
        }
    }

    pub(super) fn label_day<D: Holds>(&mut self, view: &View<'_, D>, now: Moment) {
        let rows = self.rules.market_rows;
        let before = &rows[..rows.partition_point(|row| row.date < self.rules.date)];
        let opening = (self.rules.session_open..=now.second)
            .find_map(|second| view.at(second).map(|snapshot| snapshot.spot()));
        self.labels = regime_labels(before, now.vix, opening.flatten());
    }

    pub(super) fn levels_known(&self, index: usize) -> bool {
        let Some(leg) = self.rules.document.leg_at(index) else {
            return false;
        };
        let by_expression =
            |level: &Option<LegLevel>| matches!(level, Some(LegLevel::ExprAtEntry { .. }));
        let risk = &leg.risk;
        if !by_expression(&risk.stop_loss) && !by_expression(&risk.target) {
            return true;
        }
        let Some(expressions) = self.expressions() else {
            return false;
        };
        let known = |level: &Option<LegLevel>, bound| {
            !by_expression(level)
                || expressions
                    .distance(index, bound)
                    .is_some_and(|paise| paise > 0)
        };
        known(&risk.stop_loss, Bound::Stop) && known(&risk.target, Bound::Target)
    }

    pub(super) fn fix_levels(&mut self, index: usize, t: u64) -> bool {
        let Some(leg) = self.rules.document.leg_at(index) else {
            return false;
        };
        let distance = |expressions: &Expressions, bound| {
            expressions
                .distance(index, bound)
                .filter(|paise| *paise > 0)
        };
        let fixed = |level: &Option<LegLevel>, bound, found: &Expressions| match level {
            Some(LegLevel::ExprAtEntry { .. }) => distance(found, bound).map(|paise| {
                Some(LegLevel::Points {
                    value_paise: ParamOr::Literal(paise),
                })
            }),
            other => Some(other.clone()),
        };
        let risk = &leg.risk;
        let by_expression =
            |level: &Option<LegLevel>| matches!(level, Some(LegLevel::ExprAtEntry { .. }));
        if !by_expression(&risk.stop_loss) && !by_expression(&risk.target) {
            return true;
        }
        let Some(expressions) = self.expressions() else {
            return false;
        };
        let stop = fixed(&risk.stop_loss, Bound::Stop, &expressions);
        let target = fixed(&risk.target, Bound::Target, &expressions);
        drop(expressions);
        let (Some(stop_loss), Some(target)) = (stop, target) else {
            self.event(t, "level_unknown", Some(index), json!({}));
            return false;
        };
        let mut resolved = leg.clone();
        resolved.risk.stop_loss = stop_loss;
        resolved.risk.target = target;
        self.legs[index].resolved = Some(Arc::new(resolved));
        true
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
        let mut day = std::mem::take(&mut self.condition_day);
        self.read(view, sim, last, &mut day);
        self.condition_day = day;
        if let Some(mut expressions) = self.expressions() {
            expressions.end_day(view);
        }
    }
}

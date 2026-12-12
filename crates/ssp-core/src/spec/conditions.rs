use super::crossing_walk::crossings;
use super::document::{Entry, LegLevel, OnUnresolvedLeg};
use super::expressions::{Condition, Expressions, WarmTracks, Warming};
use super::levels::Bound;
use super::regimes::regime_labels;
use super::run_market::RunMarket;
use super::strategy::{EntrySeconds, Moment, Strategy};
use super::values::ParamOr;
use crate::calendar::market::Unannualised;
use crate::clock::unix_second;
use crate::expr::{DayRange, Source, Value};
use crate::sim::between::Between;
use crate::sim::book::Sim;
use crate::view::{Holds, View};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{Arc, MutexGuard};
use time::Date;

const REALISED_VOL_UNKNOWN: &str = "realised_vol_unknown";

#[derive(Debug, Clone, Default)]
pub(super) struct ConditionDay {
    held: Vec<bool>,
    before: Vec<bool>,
    pub(super) entries: u32,
    pub(super) side_entries: Vec<u32>,
    ended_sides: Vec<usize>,
    pub(super) side: Option<usize>,
    pub(super) firing: Vec<(usize, Option<usize>)>,
    pub(super) crossing: BTreeMap<usize, Between>,
    pub(super) entering: BTreeMap<usize, Between>,
    pub(super) exit: Option<usize>,
    pub(super) entered_at: Option<u64>,
    pub(super) momentum: Option<(u64, i64, i64)>,
}

impl ConditionDay {
    pub(super) fn entries_of(&self, side: usize) -> u32 {
        self.side_entries.get(side).copied().unwrap_or(0)
    }

    fn count(&mut self, side: usize) {
        if self.side_entries.len() <= side {
            self.side_entries.resize(side + 1, 0);
        }
        self.side_entries[side] += 1;
    }

    pub(super) fn end_side(&mut self, side: usize) {
        if !self.ended_sides.contains(&side) {
            self.ended_sides.push(side);
        }
    }

    pub(super) fn has_ended(&self, side: usize) -> bool {
        self.ended_sides.contains(&side)
    }

    pub(super) fn reopen_side(&mut self, side: usize) {
        self.ended_sides.retain(|ended| *ended != side);
    }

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

fn annualisation_cause(unknown: Unannualised) -> serde_json::Value {
    match unknown {
        Unannualised::Unclassified => json!({ "cause": "unclassified_underlying" }),
        Unannualised::NoSessions => json!({ "cause": "no_sessions" }),
        Unannualised::HolidaysMissing {
            exchange,
            first_year,
            last_year,
        } => json!({
            "cause": "no_holiday_rows",
            "exchange": exchange.name(),
            "years": (first_year..=last_year).collect::<Vec<i32>>(),
        }),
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
        let annualises = self.expressions().is_some_and(|mut expressions| {
            expressions.open_day(view, document, close);
            expressions.annualises()
        });
        let unknown = self
            .rules
            .expressions
            .and_then(|day| day.sessions_per_year.err());
        if let Some(unknown) = unknown.filter(|_| annualises) {
            let cause = annualisation_cause(unknown);
            self.event(self.rules.session_open, REALISED_VOL_UNKNOWN, None, cause);
        }
    }

    fn warming(&self, previous: Option<Date>) -> Warming<'_> {
        Warming {
            document: self.rules.document,
            today: self.rules.session_close,
            previous,
        }
    }

    pub fn warm_tracks<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        previous: Option<Date>,
    ) -> Option<WarmTracks> {
        let warming = self.warming(previous);
        Some(self.expressions()?.warm_tracks(view, warming))
    }

    pub fn warm_seed<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        previous: Option<Date>,
        tracks: WarmTracks,
    ) {
        let warming = self.warming(previous);
        if let Some(mut expressions) = self.expressions() {
            expressions.warm_seed(view, warming, tracks);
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
            exit_owners,
            levels,
            previous,
            named_vix,
            ..
        } = &mut *expressions;
        let candles = self.candle_frames;
        let reading = Reading {
            strategy: self,
            view,
            sim,
            now,
            previous,
            named_vix,
        };
        let held = entries
            .iter_mut()
            .map(|entry| reading.step(entry).is_true())
            .collect();
        day.entering = match candles {
            Some(grid) => crossings(grid, entries, now.second),
            None => BTreeMap::new(),
        };
        if self.judges_entries(now.second) {
            day.before = std::mem::replace(&mut day.held, held);
        }
        day.exit = None;
        day.firing.clear();
        day.crossing.clear();
        for (index, exit) in exits.iter_mut().enumerate() {
            let fired = reading.step(exit).is_true();
            if let Some(grid) = candles
                && let Some(at) = exit.crossing(grid, now.second)
            {
                day.crossing.insert(index, at);
            }
            if fired {
                let owner = exit_owners.get(index).copied().flatten();
                day.firing.push((index, owner));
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
        let first = self
            .rising_at(t)
            .into_iter()
            .filter(|side| self.side_room(*side))
            .map(|side| (side, self.opened_by(side)))
            .find(|(_, opening)| self.flat(sim, opening));
        let Some((side, opening)) = first else {
            return;
        };
        let (found, crossing) = self.resolve_crossed(view, side, t, &opening);
        if found.is_empty() && document.on_unresolved_leg == OnUnresolvedLeg::SkipDay {
            self.close_all();
            return;
        }
        self.condition_day.entries += 1;
        self.condition_day.count(side);
        if found.is_empty() && self.per_side() {
            return;
        }
        self.start_book(sim);
        self.condition_day.side = Some(side);
        self.condition_day.entered_at = Some(t);
        self.open_entry(view, sim, now, (side, found), crossing);
    }

    pub(super) fn rising_at(&self, second: u64) -> Vec<usize> {
        if !self.judges_entries(second) {
            return Vec::new();
        }
        self.condition_day.rising().collect()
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

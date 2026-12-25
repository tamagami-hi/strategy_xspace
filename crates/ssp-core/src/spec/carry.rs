use super::document::StrategyType;
use super::entries::ENTRY_MISSED;
use super::strategy::{EnteredAt, EntrySeconds, Strategy};
use crate::clock::unix_second;
use crate::results::events::Event;
use crate::sim::book::Sim;
use serde_json::json;
use std::collections::BTreeSet;
use std::ops::Bound::{Excluded, Unbounded};
use std::sync::Arc;
use time::Date;

const EXIT_UNFILLED: &str = "exit_unfilled_at_close";

#[derive(Debug)]
pub(super) struct Holding {
    dates: Arc<BTreeSet<Date>>,
    entry_date: Option<Date>,
    expiry: Option<Date>,
    pub(super) realised_before: Option<i64>,
}

impl<'a> Strategy<'a> {
    pub fn with_holding_days(mut self, dates: Arc<BTreeSet<Date>>) -> Self {
        if self.rules.document.strategy_type != StrategyType::Intraday {
            self.holding = Some(Holding {
                dates,
                entry_date: None,
                expiry: None,
                realised_before: Some(0),
            });
        }
        self
    }

    pub fn resume_day(mut self, fresh: Self, sim: &mut Sim<'_>) -> Self {
        let rules = fresh.rules;
        let Some(holding) = &self.holding else {
            return fresh;
        };
        let ended = self.time_exited
            || self.closed_all
            || self.side_book.ended
            || holding.expiry.is_some_and(|expiry| expiry < rules.date);
        if sim.positions().is_empty() && (ended || !self.has_opened()) {
            sim.begin_cycle();
            return fresh.with_holding_days(Arc::clone(&holding.dates));
        }
        self.entry = fresh.entry;
        self.no_reentry_after = fresh.no_reentry_after;
        self.bars.new_day();
        self.breakout.new_day();
        self.rules = rules;
        self.candle_frames = fresh.candle_frames;
        self.candle_iv = fresh.candle_iv;
        self.decision_bars = fresh.decision_bars;
        self.aside = None;
        self.entered_any = false;
        self.vix_entry = None;
        self.condition_day = self.condition_day.next_day();
        let first = unix_second(rules.date, time::Time::MIDNIGHT);
        if self.exit >= first && self.exit < first.saturating_add(86_400) {
            self.exit = self.exit.min(rules.session_end.saturating_sub(1));
        }
        self
    }

    fn has_opened(&self) -> bool {
        self.legs.iter().any(|leg| leg.first_fill.is_some())
    }

    pub(super) fn entry_day(&self) -> bool {
        match &self.rules.document.strategy_type {
            StrategyType::Positional { entry_dte, .. } => {
                self.rules.chosen_dte() == entry_dte.literal()
            }
            _ => true,
        }
    }

    pub(super) fn begin_holding(&mut self, expiry: Option<Date>, sim: &Sim<'_>) {
        let exit = self.holding_exit(expiry);
        let Some(holding) = &mut self.holding else {
            return;
        };
        if holding.entry_date.is_some() {
            return;
        }
        let date = self.rules.date;
        holding.entry_date = Some(date);
        holding.expiry = expiry;
        holding.realised_before = sim.realised();
        self.exit = exit.unwrap_or(u64::MAX);
    }

    pub(super) fn holding_exit(&self, expiry: Option<Date>) -> Option<u64> {
        let holding = self.holding.as_ref()?;
        let date = self.rules.date;
        let scheduled = match &self.rules.document.strategy_type {
            StrategyType::Btst { exit_next_day_at } => holding
                .dates
                .range((Excluded(date), Unbounded))
                .next()
                .copied()
                .zip(exit_next_day_at.literal()),
            StrategyType::Positional {
                exit_dte, exit_at, ..
            } => exit_dte.literal().and_then(|dte| {
                let counted = self.rules.nearest.or(expiry)?;
                let target = self.rules.dte_day(counted, dte)?;
                holding.dates.range(target..).next()?;
                let exit_date = match target < date {
                    true => target,
                    false => *holding.dates.range(date..=target).next_back()?,
                };
                exit_at.literal().map(|clock| (exit_date, clock))
            }),
            StrategyType::Intraday => None,
        };
        scheduled.map(|(exit_date, clock)| {
            let exit = unix_second(exit_date, clock.0);
            if exit_date == date {
                exit.min(self.rules.session_end.saturating_sub(1))
            } else {
                exit
            }
        })
    }

    pub(super) fn restart_after_held_exit(&mut self, sim: &mut Sim<'_>) {
        let Some(holding) = &self.holding else {
            return;
        };
        if self.time_exited
            && sim.positions().is_empty()
            && holding
                .entry_date
                .is_some_and(|date| date < self.rules.date)
        {
            sim.begin_cycle();
            let dates = Arc::clone(&holding.dates);
            let events = std::mem::take(&mut self.events);
            let watch = std::mem::take(&mut self.breakout);
            let entered = EnteredAt {
                entered: sim.fills().iter().any(|fill| fill.opens),
                vix: self.vix_entry,
                regime_labels: std::mem::take(&mut self.labels),
            };
            let reads = (
                self.candle_frames,
                self.candle_iv,
                self.decision_bars.take(),
            );
            *self = Self::new(self.rules).with_holding_days(dates);
            (self.candle_frames, self.candle_iv, self.decision_bars) = reads;
            self.events = events;
            self.before_restart = entered;
            self.breakout = watch.after_held_exit();
        }
    }

    pub(crate) fn missed_while_held(&self, unfilled: &[u16]) -> Option<Event> {
        let held_over = self
            .holding
            .as_ref()
            .and_then(|holding| holding.entry_date)
            .is_some_and(|entered| entered < self.rules.date);
        if unfilled.is_empty() || !held_over || !self.time_exited || !self.entry_day() {
            return None;
        }
        let (at, mut detail) = self.entry_due();
        let last = match self.entry {
            EntrySeconds::At(at) => at + self.entry_window(),
            EntrySeconds::Between(_, end) => end,
        };
        if last >= self.exit {
            let document = self.rules.document;
            let named = |leg: &u16| Some(document.leg_at(usize::from(*leg))?.id.clone());
            let legs: Vec<String> = unfilled.iter().filter_map(named).collect();
            detail["reason"] = json!(EXIT_UNFILLED);
            detail["legs"] = json!(legs);
        }
        Some(Event {
            ts: (at * 1000) as i64,
            date: self.rules.date,
            kind: ENTRY_MISSED.to_string(),
            leg: None,
            key: None,
            detail: detail.to_string(),
        })
    }

    pub(super) fn cycle_realised(&self, realised: Option<i64>) -> Option<i64> {
        match &self.holding {
            None => realised,
            Some(holding) if holding.entry_date.is_none() => Some(0),
            Some(holding) => realised
                .zip(holding.realised_before)
                .and_then(|(now, before)| now.checked_sub(before)),
        }
    }
}

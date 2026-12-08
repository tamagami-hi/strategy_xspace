use super::contracts::Found;
use super::document::{Action, Entry, MomentumMove, OnUnresolvedLeg};
use super::levels::{moved, moved_by};
use super::recheck::{Recheck, Trigger};
use super::strategy::{ENTRY_AT_MAX_DELAY, EntrySeconds, Moment, Strategy};
use super::strike::Unresolved::{self, LevelUnknown};
use super::watch::Watch;
use crate::adjust::filters::filtered_by;
use crate::registry::attributes::LOT_SIZE;
use crate::results::fills::{FillReason, Side};
use crate::sim::book::Sim;
use crate::sim::order::Order;
use crate::view::{Holds, View};
use serde_json::json;

pub(super) const NO_RISK_FREE_RATE: &str = "no_risk_free_rate";
const PURGED: &str = "purged";

fn side_of(action: Action) -> Side {
    match action {
        Action::Buy => Side::Buy,
        Action::Sell => Side::Sell,
    }
}

impl Strategy<'_> {
    pub(super) fn entries<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        if !self.entry_day()
            || (!self.started
                && (!sim.positions().is_empty()
                    || (0..self.legs.len()).any(|leg| sim.has_pending(leg as u16))))
        {
            return;
        }
        if let Entry::RangeBreakout(rule) = &self.rules.document.entry {
            self.breakout_entry(view, sim, now, rule);
            return;
        }
        if matches!(
            self.rules.document.entry,
            Entry::Condition { .. } | Entry::ConditionSides { .. }
        ) {
            self.condition_entry(view, sim, now);
            return;
        }
        let t = now.second;
        match self.entry {
            EntrySeconds::At(at) => {
                if self.started || t < at {
                    return;
                }
                self.started = true;
                if t > at + ENTRY_AT_MAX_DELAY {
                    self.missed();
                    return;
                }
                if t > at {
                    self.event(t, "entry_delayed", None, json!({ "seconds": t - at }));
                }
                self.start(view, sim, now);
            }
            EntrySeconds::Between(start, end) => {
                if t < start {
                    return;
                }
                if !self.started {
                    self.started = true;
                    if t > end {
                        self.missed();
                        return;
                    }
                    self.start(view, sim, now);
                }
                if t <= end {
                    self.momentum(view, sim, now);
                    self.overall_momentum(view, sim, now);
                }
            }
        }
    }

    pub(super) fn missed(&mut self) {
        let (at, detail) = match self.entry {
            EntrySeconds::At(at) => (at, json!({ "within_seconds": ENTRY_AT_MAX_DELAY })),
            EntrySeconds::Between(start, end) => (start, json!({ "until_ts": end * 1000 })),
        };
        self.event(at, "entry_missed", None, detail);
    }

    pub(super) fn resolve_legs<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        second: u64,
        indices: &[usize],
    ) -> Vec<(usize, Found)> {
        let document = self.rules.document;
        let mut resolved = Vec::new();
        let mut unresolved = false;
        for index in indices {
            let Some(leg) = document.leg_at(*index) else {
                continue;
            };
            let found = self
                .resolve(view, leg, leg.action, second)
                .and_then(|found| {
                    self.levels_known(*index)
                        .then_some(found)
                        .ok_or(LevelUnknown)
                });
            match found {
                Ok(found) => resolved.push((*index, found)),
                Err(why) => {
                    unresolved = true;
                    self.report_unresolved(second, *index, why);
                }
            }
        }
        if unresolved && document.on_unresolved_leg == OnUnresolvedLeg::SkipDay {
            self.event(second, "skip_day", None, json!({}));
            return Vec::new();
        }
        resolved
    }

    fn start<D: Holds>(&mut self, view: &View<'_, D>, sim: &mut Sim<'_>, now: Moment) {
        let document = self.rules.document;
        let every: Vec<usize> = (0..document.legs.len()).collect();
        let waits = matches!(document.entry, Entry::OverallMomentum { .. });
        for (index, found) in self.resolve_legs(view, now.second, &every) {
            let leg = &document.legs[index];
            let watched_price = self.adopt(index, found, now.second);
            if leg.momentum.is_some() || waits {
                self.legs[index].noted = watched_price;
                self.legs[index].bar_seen = now.second;
            } else {
                self.open(view, sim, now, index, FillReason::Entry, leg.action);
            }
        }
    }

    pub(super) fn signed(action: Action, price: i64) -> i64 {
        match action {
            Action::Sell => price,
            Action::Buy => -price,
        }
    }

    fn combined_now<D: Holds>(&mut self, view: &mut View<'_, D>, second: u64) -> Option<i64> {
        let document = self.rules.document;
        let mut seen = Vec::new();
        for (index, leg) in document.legs.iter().enumerate() {
            let Some(contract) = self.legs[index].contract.clone() else {
                continue;
            };
            let watch = Watch {
                index,
                instrument: &contract,
                leg,
                action: leg.action,
            };
            let prices = self.prices(view, watch, second, 0);
            seen.push(prices.last().map(|price| Self::signed(leg.action, *price)));
        }
        let known: Option<Vec<i64>> = seen.into_iter().collect();
        known.map(|prices| prices.iter().sum::<i64>().abs())
    }

    fn overall_momentum<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let document = self.rules.document;
        let Entry::OverallMomentum {
            direction,
            value_paise,
            ..
        } = &document.entry
        else {
            return;
        };
        if self.legs.iter().any(|leg| leg.entered) {
            return;
        }
        let noted: Option<Vec<i64>> = document
            .legs
            .iter()
            .zip(&self.legs)
            .filter(|(_, day)| day.contract.is_some())
            .map(|(leg, day)| Some(Self::signed(leg.action, day.noted?)))
            .collect();
        let (Some(noted), Some(points)) = (noted, value_paise.literal()) else {
            return;
        };
        let up = *direction == MomentumMove::PointsUp;
        let noted = noted.iter().sum::<i64>().abs();
        let Some(combined) = self.combined_now(view, now.second) else {
            return;
        };
        let trigger = if up {
            noted.checked_add(points)
        } else {
            noted.checked_sub(points)
        };
        self.condition_day.momentum = trigger.map(|trigger| (now.second, combined, trigger));
        if !moved_by(up, noted, combined, points) {
            return;
        }
        let recheck = Recheck::Overall { up, noted, points };
        for (index, leg) in document.legs.iter().enumerate() {
            let opened = self.legs[index].contract.is_some()
                && self.open(view, sim, now, index, FillReason::Entry, leg.action);
            if opened {
                self.note_recheck(sim, index, recheck);
            }
        }
    }

    pub(super) fn adopt(&mut self, index: usize, found: Found, second: u64) -> Option<i64> {
        let (contract, lot, watched_price) = found;
        let archive_lot = contract
            .option_details()
            .is_none()
            .then(|| {
                self.rules
                    .registry
                    .attribute(contract.security_id, LOT_SIZE)
            })
            .flatten()
            .and_then(|lot| lot.parse::<i32>().ok())
            .filter(|archive| *archive != lot.size);
        self.legs[index].contract = Some(contract);
        self.legs[index].lot = Some(lot);
        if let Some(archive) = archive_lot {
            let detail = json!({ "table": lot.size, "archive": archive, "row": lot.row });
            self.event(second, "lot_disagreement", Some(index), detail);
        }
        watched_price
    }

    pub(super) fn report_unresolved(&mut self, second: u64, index: usize, why: Unresolved) {
        let detail = json!({ "reason": why.name() });
        self.event(second, "unresolved_leg", Some(index), detail);
        let reported = self
            .events
            .iter()
            .any(|event| event.kind == NO_RISK_FREE_RATE);
        if why == Unresolved::NoRiskFreeRate && !reported {
            let detail = json!({ "date": self.rules.date.to_string() });
            self.event(second, NO_RISK_FREE_RATE, None, detail);
        }
    }

    fn momentum<D: Holds>(&mut self, view: &mut View<'_, D>, sim: &mut Sim<'_>, now: Moment) {
        let document = self.rules.document;
        for (index, leg) in document.legs.iter().enumerate() {
            let day = &self.legs[index];
            let (Some(momentum), Some(contract), Some(noted)) =
                (&leg.momentum, day.contract.clone(), day.noted)
            else {
                continue;
            };
            if day.entered {
                continue;
            }
            let watch = Watch {
                index,
                instrument: &contract,
                leg,
                action: leg.action,
            };
            let prices = self.prices(view, watch, now.second, 0);
            let entering = prices.iter().any(|price| moved(momentum, noted, *price));
            if entering && self.open(view, sim, now, index, FillReason::Entry, leg.action) {
                let trigger = Trigger::Moved { noted };
                let recheck = Recheck::Price {
                    trigger,
                    armed: None,
                };
                self.note_recheck(sim, index, recheck);
            }
        }
    }

    pub(super) fn open<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
        index: usize,
        reason: FillReason,
        action: Action,
    ) -> bool {
        if self.rules.entries_end.is_some_and(|end| now.second >= end) {
            self.aside = Some(PURGED);
        }
        if self.aside.is_some() || !self.fix_levels(index, now.second) {
            return false;
        }
        if reason == FillReason::Entry
            && let Some(exit) = self.legs[index]
                .contract
                .as_ref()
                .and_then(|contract| self.holding_exit(contract.expiry()))
            && now.second >= exit
        {
            self.close_all();
            self.event(
                now.second,
                "entry_after_holding_exit",
                Some(index),
                json!({ "scheduled_exit_ts": exit * 1000 }),
            );
            return false;
        }
        if !self.entered_any {
            self.label_day(view, now);
            let removed = self
                .rules
                .in_run
                .and_then(|settings| filtered_by(settings, &self.keys(now, true)));
            if let Some(filter) = removed {
                self.aside = Some(filter);
                self.event(now.second, "skip_filter", None, json!({ "filter": filter }));
                return false;
            }
            self.entered_any = true;
            self.vix_entry = now.vix;
        }
        let lots = self
            .rules
            .document
            .leg_at(index)
            .and_then(|leg| leg.lots.literal())
            .and_then(|lots| i32::try_from(lots).ok());
        let (Some(contract), Some(lot), Some(lots)) = (
            self.legs[index].contract.clone(),
            self.legs[index].lot,
            lots,
        ) else {
            return false;
        };
        let order = Order {
            leg: index as u16,
            instrument: contract.clone(),
            side: side_of(action),
            lots,
            lot,
            reason,
            re_entry_count: (self.legs[index].reentries + self.overall_reentries) as i16,
            vix: now.vix,
        };
        match sim.decide(view, now.second, order) {
            Ok(()) => {
                self.begin_holding(contract.expiry(), sim);
                self.legs[index].entered = true;
                true
            }
            Err(refusal) => {
                let detail = json!({ "refusal": refusal.name() });
                self.event(now.second, "order_refused", Some(index), detail);
                false
            }
        }
    }
}

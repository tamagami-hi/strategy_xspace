use super::contracts::Found;
use super::document::{Action, Entry, MomentumMove};
use super::legs_resolved::Tried;
use super::levels::{moved, moved_by, side_of};
use super::recheck::{Recheck, Trigger};
use super::strategy::{EntrySeconds, Moment, Strategy};
use super::watch::Watch;
use crate::adjust::filters::filtered_by;
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::sim::order::Order;
use crate::view::{Holds, View};
use serde_json::{Value, json};

pub(super) const ENTRY_MISSED: &str = "entry_missed";
const PURGED: &str = "purged";

impl Strategy<'_> {
    pub(super) fn entries<D: Holds>(&mut self, view: &mut View<D>, sim: &mut Sim<'_>, now: Moment) {
        if !self.entry_day()
            || (!self.started
                && (!sim.positions().is_empty()
                    || (0..self.legs.len()).any(|leg| sim.has_pending(leg as u16))))
        {
            return;
        }
        let document = self.rules.document;
        if let Some(rule) = &document.one_at_a_time {
            self.one_at_a_time(view, sim, now, rule);
            return;
        }
        if let Entry::RangeBreakout(rule) = &document.entry {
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
                if t > at + self.entry_window() {
                    self.started = true;
                    self.missed();
                    return;
                }
                let Some(tried) = self.captured_legs(view, t) else {
                    return;
                };
                self.started = true;
                if t > at {
                    self.event(t, "entry_delayed", None, json!({ "seconds": t - at }));
                }
                self.start(view, sim, now, tried);
            }
            EntrySeconds::Between(start, end) => {
                if t < start {
                    return;
                }
                if !self.started {
                    if t > end {
                        self.started = true;
                        self.missed();
                        return;
                    }
                    let Some(tried) = self.captured_legs(view, t) else {
                        return;
                    };
                    self.started = true;
                    self.start(view, sim, now, tried);
                }
                if t <= end {
                    self.momentum(view, sim, now);
                    self.overall_momentum(view, sim, now);
                }
            }
        }
    }

    pub(super) fn missed(&mut self) {
        let (at, detail) = self.entry_due();
        self.event(at, ENTRY_MISSED, None, detail);
        if let Some(why) = self.entry_spot.take() {
            self.spot_unknown(at, None, why);
        }
    }

    pub(super) fn entry_due(&self) -> (u64, Value) {
        match self.entry {
            EntrySeconds::At(at) => (at, json!({ "within_seconds": self.entry_window() })),
            EntrySeconds::Between(start, end) => (start, json!({ "until_ts": end * 1000 })),
        }
    }

    fn start<D: Holds>(&mut self, view: &View<D>, sim: &mut Sim<'_>, now: Moment, tried: Tried) {
        let document = self.rules.document;
        let waits = matches!(document.entry, Entry::OverallMomentum { .. });
        for (index, found) in self.settle_legs(now.second, tried) {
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

    fn combined_now<D: Holds>(&mut self, view: &mut View<D>, second: u64) -> Option<i64> {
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

    fn overall_momentum<D: Holds>(&mut self, view: &mut View<D>, sim: &mut Sim<'_>, now: Moment) {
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
        let (contract, lot, watched_price, header_lot) = found;
        let archive_lot = header_lot
            .and_then(|lot| i32::try_from(lot).ok())
            .filter(|archive| *archive != lot.size);
        self.legs[index].contract = Some(contract);
        self.legs[index].lot = Some(lot);
        if let Some(archive) = archive_lot {
            let detail = json!({ "table": lot.size, "archive": archive, "row": lot.row });
            self.event(second, "lot_disagreement", Some(index), detail);
        }
        watched_price
    }

    fn momentum<D: Holds>(&mut self, view: &mut View<D>, sim: &mut Sim<'_>, now: Moment) {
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
        view: &View<D>,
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
                let armed = self.legs[index].armed;
                self.legs[index].armed = armed.filter(|armed| !armed.waits_for_floor());
                if reason == FillReason::Entry {
                    self.note_entered(now.second, index);
                }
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

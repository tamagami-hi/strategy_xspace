use super::document::{Action, OnUnresolvedLeg};
use super::levels::{came_back, moved};
use super::strategy::{ENTRY_AT_MAX_DELAY, EntrySeconds, Moment, Strategy};
use super::strike::Unresolved;
use crate::adjust::filters::filtered_by;
use crate::registry::attributes::LOT_SIZE;
use crate::results::fills::{FillReason, Side};
use crate::sim::book::Sim;
use crate::sim::order::Order;
use crate::view::{Holds, View};
use serde_json::json;

const NO_RISK_FREE_RATE: &str = "no_risk_free_rate";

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

    fn start<D: Holds>(&mut self, view: &View<'_, D>, sim: &mut Sim<'_>, now: Moment) {
        let document = self.rules.document;
        let mut resolved = Vec::new();
        let mut unresolved = false;
        for (index, leg) in document.legs.iter().enumerate() {
            match self.resolve(view, leg, now.second) {
                Ok(found) => resolved.push((index, found)),
                Err(why) => {
                    unresolved = true;
                    self.report_unresolved(now.second, index, why);
                }
            }
        }
        if unresolved && document.on_unresolved_leg == OnUnresolvedLeg::SkipDay {
            self.event(now.second, "skip_day", None, json!({}));
            return;
        }
        for (index, (contract, lot, watched_price)) in resolved {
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
                self.event(now.second, "lot_disagreement", Some(index), detail);
            }
            match document.legs[index].momentum {
                Some(_) => {
                    self.legs[index].noted = watched_price;
                    self.legs[index].bar_seen = now.second;
                }
                None => {
                    self.open(view, sim, now, index, FillReason::Entry);
                }
            }
        }
    }

    fn report_unresolved(&mut self, second: u64, index: usize, why: Unresolved) {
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
            let prices = self.prices(view, index, &contract, leg, now.second, 0);
            if prices.iter().any(|price| moved(momentum, noted, *price)) {
                self.open(view, sim, now, index, FillReason::Entry);
            }
        }
    }

    pub(super) fn reentries<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let late = self
            .no_reentry_after
            .is_some_and(|after| now.second > after);
        let document = self.rules.document;
        for (index, leg) in document.legs.iter().enumerate() {
            if !self.legs[index].armed {
                continue;
            }
            if late {
                self.legs[index].armed = false;
                continue;
            }
            let id = index as u16;
            if sim.position(id).is_some() || sim.has_pending(id) {
                continue;
            }
            let (Some(contract), Some(first)) = (
                self.legs[index].contract.clone(),
                self.legs[index].first_fill,
            ) else {
                continue;
            };
            let prices = self.prices(view, index, &contract, leg, now.second, 0);
            if prices
                .iter()
                .any(|price| came_back(leg.action, *price, first))
            {
                self.legs[index].reentries += 1;
                if self.open(view, sim, now, index, FillReason::ReEntry) {
                    self.legs[index].armed = false;
                } else {
                    self.legs[index].reentries -= 1;
                }
            }
        }
    }

    fn open<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
        index: usize,
        reason: FillReason,
    ) -> bool {
        if self.aside.is_some() {
            return false;
        }
        if reason == FillReason::Entry
            && let Some(exit) = self.legs[index]
                .contract
                .as_ref()
                .and_then(|contract| contract.expiry())
                .and_then(|expiry| self.holding_exit(expiry))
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
        let leg = &self.rules.document.legs[index];
        let lots = leg.lots.literal().and_then(|lots| i32::try_from(lots).ok());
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
            side: side_of(leg.action),
            lots,
            lot,
            reason,
            re_entry_count: self.legs[index].reentries as i16,
            vix: now.vix,
        };
        match sim.decide(view, now.second, order) {
            Ok(()) => {
                if let Some(expiry) = contract.expiry() {
                    self.begin_holding(expiry, sim);
                }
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

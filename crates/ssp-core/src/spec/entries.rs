use super::document::{Action, Instrument, Leg, OnUnresolvedLeg, OptionSide};
use super::levels::{came_back, moved, watched};
use super::strategy::{ENTRY_AT_MAX_DELAY, EntrySeconds, Moment, Strategy};
use super::strike::{Unresolved, chain_side, selection_price, strike_position};
use crate::adjust::filters::filtered_by;
use crate::results::fills::{FillReason, Side};
use crate::results::trades::OptionType;
use crate::sim::book::Sim;
use crate::sim::order::Order;
use crate::sim::quote::{Instrument as Contract, Quotes};
use crate::view::{Snapshot, View};
use serde_json::json;

fn side_of(action: Action) -> Side {
    match action {
        Action::Buy => Side::Buy,
        Action::Sell => Side::Sell,
    }
}

impl Strategy<'_> {
    pub(super) fn entries(&mut self, view: &View<'_>, sim: &mut Sim<'_>, now: Moment) {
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

    fn start(&mut self, view: &View<'_>, sim: &mut Sim<'_>, now: Moment) {
        let Some(snapshot) = view.latest() else {
            return;
        };
        let document = self.rules.document;
        let mut resolved = Vec::new();
        let mut unresolved = false;
        for (index, leg) in document.legs.iter().enumerate() {
            match self.resolve(view, &snapshot, leg, now.second) {
                Ok(found) => resolved.push((index, found)),
                Err(why) => {
                    unresolved = true;
                    let detail = json!({ "reason": why.name() });
                    self.event(now.second, "unresolved_leg", Some(index), detail);
                }
            }
        }
        if unresolved && document.on_unresolved_leg == OnUnresolvedLeg::SkipDay {
            self.event(now.second, "skip_day", None, json!({}));
            return;
        }
        for (index, (contract, watched_price)) in resolved {
            self.legs[index].contract = Some(contract);
            match document.legs[index].momentum {
                Some(_) => self.legs[index].noted = watched_price,
                None => {
                    self.open(view, sim, now, index, FillReason::Entry);
                }
            }
        }
    }

    fn resolve(
        &self,
        view: &View<'_>,
        snapshot: &Snapshot<'_>,
        leg: &Leg,
        t: u64,
    ) -> Result<(Contract, Option<i64>), Unresolved> {
        let Instrument::Option { side } = leg.instrument else {
            return Err(Unresolved::InstrumentNotBuilt);
        };
        let position = strike_position(
            snapshot,
            leg.strike.as_ref().ok_or(Unresolved::NoStrike)?,
            side,
        )?;
        let chain = chain_side(side);
        selection_price(
            snapshot,
            chain,
            position,
            self.rules.document.selection_price,
        )
        .ok_or(Unresolved::NoPrice)?;
        let security_id = snapshot
            .security_id(chain, position)
            .ok_or(Unresolved::NoSecurityId)?;
        self.rules.lot.ok_or(Unresolved::NoLotSize)?;
        let lots = leg.lots.literal().and_then(|lots| i32::try_from(lots).ok());
        lots.ok_or(Unresolved::TooManyLots)?;
        let contract = Contract::option(
            security_id,
            match side {
                OptionSide::Ce => OptionType::Ce,
                OptionSide::Pe => OptionType::Pe,
            },
            snapshot.strikes()[position],
            snapshot.expiry_date(),
        );
        let watched_price = Quotes::at(view, &contract, t)
            .and_then(|quote| watched(&quote, leg.risk.check_on, leg.action));
        if leg.momentum.is_some() && watched_price.is_none() {
            return Err(Unresolved::NoPrice);
        }
        Ok((contract, watched_price))
    }

    fn momentum(&mut self, view: &View<'_>, sim: &mut Sim<'_>, now: Moment) {
        let document = self.rules.document;
        for (index, leg) in document.legs.iter().enumerate() {
            let day = &self.legs[index];
            let (Some(momentum), Some(contract), Some(noted)) =
                (&leg.momentum, day.contract.as_ref(), day.noted)
            else {
                continue;
            };
            if day.entered {
                continue;
            }
            let price = Quotes::at(view, contract, now.second)
                .and_then(|quote| watched(&quote, leg.risk.check_on, leg.action));
            if price.is_some_and(|price| moved(momentum, noted, price)) {
                self.open(view, sim, now, index, FillReason::Entry);
            }
        }
    }

    pub(super) fn reentries(&mut self, view: &View<'_>, sim: &mut Sim<'_>, now: Moment) {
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
                self.legs[index].contract.as_ref(),
                self.legs[index].first_fill,
            ) else {
                continue;
            };
            let price = Quotes::at(view, contract, now.second)
                .and_then(|quote| watched(&quote, leg.risk.check_on, leg.action));
            if price.is_some_and(|price| came_back(leg.action, price, first)) {
                self.legs[index].reentries += 1;
                if self.open(view, sim, now, index, FillReason::ReEntry) {
                    self.legs[index].armed = false;
                } else {
                    self.legs[index].reentries -= 1;
                }
            }
        }
    }

    fn open(
        &mut self,
        view: &View<'_>,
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
        let (Some(contract), Some(lot), Some(lots)) =
            (self.legs[index].contract.clone(), self.rules.lot, lots)
        else {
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

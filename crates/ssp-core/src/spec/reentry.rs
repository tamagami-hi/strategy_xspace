use super::document::{Action, Leg, ReentryKind, ReentryOn};
use super::floor::{UNDER_MIN_PREMIUM, ends_wait, has_floor};
use super::levels::{came_back, moved};
use super::recheck::{Recheck, Trigger};
use super::strategy::{Moment, Strategy};
use super::strike::Unresolved;
use super::watch::Watch;
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::view::{Holds, View};
use serde_json::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArmedBy {
    Leg,
    Overall,
    Lazy { by: usize, on: ReentryOn },
    Floor,
}

fn on_name(on: ReentryOn) -> &'static str {
    match on {
        ReentryOn::StopLoss => "stop_loss",
        ReentryOn::Target => "target",
        ReentryOn::Both => "both",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Armed {
    kind: ReentryKind,
    by: ArmedBy,
    from: u64,
    noted: bool,
    floored: bool,
}

impl Armed {
    fn new(kind: ReentryKind, by: ArmedBy, from: u64) -> Self {
        Self {
            kind,
            by,
            from,
            noted: false,
            floored: false,
        }
    }

    pub(super) fn floor_wait(kind: ReentryKind, from: u64) -> Self {
        Self {
            floored: true,
            ..Self::new(kind, ArmedBy::Floor, from)
        }
    }

    pub(super) fn waits_for_floor(self) -> bool {
        self.by == ArmedBy::Floor
    }

    pub(super) fn under_floor(self) -> bool {
        self.floored
    }

    pub(super) fn floor_wait_from(self, second: u64) -> bool {
        self.waits_for_floor() && self.from == second
    }

    pub(super) fn kind(self) -> ReentryKind {
        self.kind
    }

    pub(super) fn action(self, leg: &Leg) -> Action {
        if self.kind.reverses() {
            leg.action.opposite()
        } else {
            leg.action
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Waiting<'l> {
    index: usize,
    leg: &'l Leg,
    armed: Armed,
}

impl Strategy<'_> {
    pub(super) fn late(&self, now: Moment) -> bool {
        self.no_reentry_after
            .is_some_and(|after| now.second > after)
    }

    pub(super) fn reentries<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let late = self.late(now);
        if late {
            self.end_floor_waits(now.second, "no_reentry_after");
        }
        let document = self.rules.document;
        for (index, leg) in document.every_leg().enumerate() {
            let Some(armed) = self.legs[index].armed else {
                continue;
            };
            if late {
                self.legs[index].armed = None;
                continue;
            }
            let id = index as u16;
            if armed.from >= now.second || sim.position(id).is_some() || sim.has_pending(id) {
                continue;
            }
            self.wait(view, sim, now, Waiting { index, leg, armed });
        }
    }

    fn wait<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        waiting: Waiting<'_>,
    ) {
        let Waiting { index, leg, armed } = waiting;
        if armed.waits_for_floor() && self.before_combined_move() {
            return;
        }
        match armed.kind {
            ReentryKind::ReCost | ReentryKind::ReCostReverse => {
                let (Some(contract), Some(first)) = (
                    self.legs[index].contract.clone(),
                    self.legs[index].first_fill,
                ) else {
                    return;
                };
                let watch = Watch {
                    index,
                    instrument: &contract,
                    leg,
                    action: leg.action,
                };
                let prices = self.prices(view, watch, now.second, 0);
                if prices
                    .iter()
                    .any(|price| came_back(leg.action, *price, first))
                {
                    self.enter(view, sim, now, waiting);
                }
            }
            ReentryKind::ReMomentum | ReentryKind::ReMomentumReverse if leg.momentum.is_some() => {
                self.wait_for_move(view, sim, now, waiting);
            }
            _ => {
                if self.re_resolve(view, now, waiting).is_some() {
                    self.enter(view, sim, now, waiting);
                }
            }
        }
    }

    fn wait_for_move<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        waiting: Waiting<'_>,
    ) {
        let Waiting { index, leg, armed } = waiting;
        if !armed.noted {
            if let Some(noted) = self.re_resolve(view, now, waiting) {
                let day = &mut self.legs[index];
                day.noted = noted;
                day.bar_seen = now.second;
                day.armed = Some(Armed {
                    noted: true,
                    ..armed
                });
            }
            return;
        }
        let (Some(momentum), Some(contract), Some(noted)) = (
            &leg.momentum,
            self.legs[index].contract.clone(),
            self.legs[index].noted,
        ) else {
            return;
        };
        let watch = Watch {
            index,
            instrument: &contract,
            leg,
            action: armed.action(leg),
        };
        let prices = self.prices(view, watch, now.second, 0);
        if prices.iter().any(|price| moved(momentum, noted, *price)) {
            self.enter(view, sim, now, waiting);
        }
    }

    fn re_resolve<D: Holds>(
        &mut self,
        view: &View<D>,
        now: Moment,
        waiting: Waiting<'_>,
    ) -> Option<Option<i64>> {
        let Waiting { index, leg, armed } = waiting;
        match self.resolve(view, leg, armed.action(leg), now.second) {
            Ok(found) => Some(self.adopt(index, found, now.second)),
            Err(Unresolved::UnderMinPremium(floor)) => {
                if !armed.floored {
                    self.event(now.second, UNDER_MIN_PREMIUM, Some(index), floor.detail());
                }
                self.legs[index].armed = Some(Armed {
                    floored: true,
                    ..armed
                });
                None
            }
            Err(why) if has_floor(leg) && !ends_wait(why) => None,
            Err(why) => {
                self.legs[index].armed = None;
                self.report_unresolved(now.second, index, why);
                None
            }
        }
    }

    fn enter<D: Holds>(
        &mut self,
        view: &View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        waiting: Waiting<'_>,
    ) {
        let Waiting { index, leg, armed } = waiting;
        let counted = armed.by == ArmedBy::Leg;
        if counted {
            self.legs[index].reentries += 1;
        }
        let reason = if matches!(armed.by, ArmedBy::Lazy { .. } | ArmedBy::Floor) {
            FillReason::Entry
        } else {
            FillReason::ReEntry
        };
        if self.open(view, sim, now, index, reason, armed.action(leg)) {
            self.legs[index].armed = None;
            if armed.waits_for_floor() {
                self.count_waited_entry(sim, now.second);
            }
            if let ArmedBy::Lazy { by, on } = armed.by {
                self.adjusted(index, by, on, now.second);
            }
            if let Some(trigger) = self.trigger_of(index, leg, armed) {
                let recheck = Recheck::Price {
                    trigger,
                    armed: Some(armed),
                };
                self.note_recheck(sim, index, recheck);
            }
        } else if counted {
            self.legs[index].reentries -= 1;
        }
    }

    fn trigger_of(&self, index: usize, leg: &Leg, armed: Armed) -> Option<Trigger> {
        let day = &self.legs[index];
        match armed.kind {
            ReentryKind::ReCost | ReentryKind::ReCostReverse => Some(Trigger::CameBack {
                first: day.first_fill?,
            }),
            ReentryKind::ReMomentum | ReentryKind::ReMomentumReverse if leg.momentum.is_some() => {
                Some(Trigger::Moved { noted: day.noted? })
            }
            _ => None,
        }
    }

    pub(super) fn rearm(&mut self, index: usize, armed: Armed) {
        self.legs[index].armed = Some(armed);
        if armed.by == ArmedBy::Leg {
            let day = &mut self.legs[index];
            day.reentries = day.reentries.saturating_sub(1);
        }
    }

    pub(super) fn arm(&mut self, index: usize, leg: &Leg, on: ReentryOn, t: u64) {
        let Some(reentry) = &leg.reentry else {
            return;
        };
        let limit = reentry.max_count.literal().unwrap_or(0);
        let matches = reentry.on == ReentryOn::Both || reentry.on == on;
        if matches && self.legs[index].reentries < limit {
            self.legs[index].armed = Some(Armed::new(reentry.kind, ArmedBy::Leg, t));
            let named = on_name(on);
            self.event(t, "re_entry_armed", Some(index), json!({ "on": named }));
        }
    }

    pub(super) fn open_lazy(&mut self, sim: &Sim<'_>, by: usize, on: ReentryOn, t: u64) {
        let document = self.rules.document;
        let Some(stopped) = document.leg_at(by) else {
            return;
        };
        let names = if on == ReentryOn::StopLoss {
            &stopped.on_stop_loss.open_lazy
        } else {
            &stopped.on_target.open_lazy
        };
        for name in names {
            let Some(index) = document.lazy_index(name) else {
                continue;
            };
            let Some(leg) = document.leg_at(index) else {
                continue;
            };
            let id = index as u16;
            if sim.position(id).is_some() || sim.has_pending(id) || self.legs[index].armed.is_some()
            {
                continue;
            }
            let kind = if leg.momentum.is_some() {
                ReentryKind::ReMomentum
            } else {
                ReentryKind::ReAsap
            };
            self.legs[index].armed = Some(Armed::new(kind, ArmedBy::Lazy { by, on }, t));
            let detail = json!({ "by": stopped.id, "on": on_name(on) });
            self.event(t, "lazy_armed", Some(index), detail);
        }
    }

    fn adjusted(&mut self, index: usize, by: usize, on: ReentryOn, t: u64) {
        let Some(stopped) = self.rules.document.leg_at(by) else {
            return;
        };
        let detail = json!({ "by": stopped.id, "on": on_name(on) });
        self.event(t, "adjustment", Some(index), detail);
    }

    pub(super) fn arm_overall(&mut self, on: ReentryOn, t: u64) {
        let Some(rule) = &self.rules.document.overall_reentry else {
            return;
        };
        let limit = rule.max_count.literal().unwrap_or(0);
        let matches = rule.on == ReentryOn::Both || rule.on == on;
        if matches && self.overall_reentries < limit {
            self.overall_armed = Some((rule.kind, t));
            self.event(t, "overall_reentry_armed", None, json!({}));
        }
    }

    pub(super) fn rearm_overall(&mut self, sim: &Sim<'_>, now: Moment) {
        let Some((kind, from)) = self.overall_armed else {
            return;
        };
        if self.late(now) {
            self.overall_armed = None;
            return;
        }
        let flat = sim.positions().is_empty()
            && (0..self.legs.len()).all(|leg| !sim.has_pending(leg as u16));
        let Some((_, base)) = self.cycle_start(now.realised) else {
            return;
        };
        if !flat || from >= now.second {
            return;
        }
        self.overall_armed = None;
        self.overall_reentries += 1;
        self.closed_all = false;
        self.side_book.ended = false;
        if let Some(side) = self.condition_day.side {
            self.condition_day.reopen_side(side);
        }
        self.overall.restart(base);
        for leg in &mut self.legs {
            leg.first_premium = None;
        }
        for index in self.book_legs() {
            self.legs[index].armed = Some(Armed::new(kind, ArmedBy::Overall, from));
        }
    }
}

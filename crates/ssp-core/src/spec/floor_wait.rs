use super::document::{Entry, OnUnresolvedLeg, ReentryKind};
use super::floor::{FLOOR_WAIT_ENDED, Floor, UNDER_MIN_PREMIUM};
use super::reentry::Armed;
use super::strategy::Strategy;
use crate::sim::book::Sim;
use serde_json::json;

impl Strategy<'_> {
    pub(super) fn wait_for_floor(&mut self, index: usize, floor: Floor, t: u64) {
        let Some(leg) = self.rules.document.leg_at(index) else {
            return;
        };
        let kind = if leg.momentum.is_some() {
            ReentryKind::ReMomentum
        } else {
            ReentryKind::ReAsap
        };
        self.legs[index].armed = Some(Armed::floor_wait(kind, t));
        self.event(t, UNDER_MIN_PREMIUM, Some(index), floor.detail());
    }

    pub(super) fn floor_waits_from(&self, indices: &[usize], t: u64) -> bool {
        indices.iter().any(|index| {
            self.legs[*index]
                .armed
                .is_some_and(|armed| armed.floor_wait_from(t))
        })
    }

    pub(super) fn before_combined_move(&self) -> bool {
        matches!(self.rules.document.entry, Entry::OverallMomentum { .. })
            && !self.legs.iter().any(|leg| leg.entered)
    }

    pub(super) fn end_floor_waits(&mut self, second: u64, reason: &str) {
        for index in 0..self.legs.len() {
            if self.legs[index].armed.is_some_and(Armed::under_floor) {
                self.legs[index].armed = None;
                let detail = json!({ "reason": reason });
                self.event(second, FLOOR_WAIT_ENDED, Some(index), detail);
            }
        }
    }

    pub(super) fn no_leg_opened(&mut self, side: usize, opening: &[usize], t: u64) {
        if self.floor_waits_from(opening, t) {
            self.condition_day.waiting = Some(side);
        } else if self.rules.document.on_unresolved_leg == OnUnresolvedLeg::SkipDay {
            self.close_all();
        }
    }

    pub(super) fn count_condition_entry(&mut self, sim: &Sim<'_>, side: usize, t: u64) {
        let day = &mut self.condition_day;
        day.entries += 1;
        day.count(side);
        day.side = Some(side);
        day.entered_at = Some(t);
        day.waiting = None;
        self.start_book(sim);
    }

    pub(super) fn count_waited_entry(&mut self, sim: &Sim<'_>, t: u64) {
        if let Some(side) = self.condition_day.waiting {
            self.count_condition_entry(sim, side, t);
        }
    }
}

use super::document::{Entry, ReentryKind};
use super::floor::{Floor, UNDER_MIN_PREMIUM};
use super::reentry::Armed;
use super::strategy::Strategy;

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
}

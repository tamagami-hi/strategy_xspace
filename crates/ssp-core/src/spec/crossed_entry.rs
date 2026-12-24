use super::contracts::Found;
use super::document::Instrument;
use super::recheck::Recheck;
use super::strategy::{Moment, Strategy};
use crate::results::fills::FillReason;
use crate::sim::between::Between;
use crate::sim::book::Sim;
use crate::view::{Holds, View};

fn spot_between<D: Holds>(view: &View<D>, at: Between, second: u64) -> Option<i64> {
    let from = view.at(at.from)?.spot()? as f64;
    let to = view.at(second)?.spot()? as f64;
    Some((from + at.fraction * (to - from)).round() as i64)
}

impl Strategy<'_> {
    fn opens_an_option(&self, opening: &[usize]) -> bool {
        let legs = &self.rules.document.legs;
        opening
            .iter()
            .any(|index| matches!(legs[*index].instrument, Instrument::Option { .. }))
    }

    pub(super) fn resolve_crossed<D: Holds>(
        &mut self,
        view: &View<D>,
        side: usize,
        second: u64,
        opening: &[usize],
    ) -> (Vec<(usize, Found)>, Option<Between>) {
        let crossing = self.condition_day.entering.get(&side).copied();
        let spot = crossing.and_then(|at| spot_between(view, at, second));
        self.atm_spot = spot;
        let found = self.resolve_legs(view, second, opening);
        self.atm_spot = None;
        let placed = spot.is_some() || !self.opens_an_option(opening);
        (found, crossing.filter(|_| placed))
    }

    pub(super) fn open_entry<D: Holds>(
        &mut self,
        view: &View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        (side, found): (usize, Vec<(usize, Found)>),
        crossing: Option<Between>,
    ) {
        let document = self.rules.document;
        sim.fill_between(crossing);
        for (index, found) in found {
            let leg = &document.legs[index];
            self.legs[index].armed = None;
            self.adopt(index, found, now.second);
            if self.open(view, sim, now, index, FillReason::Entry, leg.action) {
                self.note_recheck(sim, index, Recheck::Condition { side });
            }
        }
        sim.fill_between(None);
    }
}

use super::contracts::Found;
use super::document::OnUnresolvedLeg;
use super::strategy::Strategy;
use super::strike::Unresolved::{self, LevelUnknown};
use crate::view::{Holds, View};
use serde_json::json;

pub(super) const NO_RISK_FREE_RATE: &str = "no_risk_free_rate";

pub(super) type Tried = Vec<(usize, Result<Found, Unresolved>)>;

impl Strategy<'_> {
    pub(super) fn resolve_legs<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        indices: &[usize],
    ) -> Vec<(usize, Found)> {
        let tried = self.try_legs(view, second, indices);
        self.settle_legs(second, tried)
    }

    pub(super) fn try_legs<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        indices: &[usize],
    ) -> Tried {
        let document = self.rules.document;
        let mut tried = Vec::new();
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
            tried.push((*index, found));
        }
        tried
    }

    pub(super) fn captured_legs<D: Holds>(&mut self, view: &View<D>, second: u64) -> Option<Tried> {
        let every: Vec<usize> = (0..self.rules.document.legs.len()).collect();
        let tried = self.try_legs(view, second, &every);
        let unpriced = |found: &Result<Found, Unresolved>| {
            matches!(found, Err(Unresolved::NoSpot | Unresolved::NoPrice))
        };
        let no_spot = |(_, found): &(usize, _)| matches!(found, Err(Unresolved::NoSpot));
        self.note_entry_spot(view, tried.iter().any(no_spot));
        (!tried.iter().any(|(_, found)| unpriced(found))).then_some(tried)
    }

    pub(super) fn settle_legs(&mut self, second: u64, tried: Tried) -> Vec<(usize, Found)> {
        let mut resolved = Vec::new();
        let mut unresolved = Vec::new();
        let mut floored = Vec::new();
        for (index, found) in tried {
            match found {
                Ok(found) => resolved.push((index, found)),
                Err(Unresolved::UnderMinPremium(floor)) => floored.push((index, floor)),
                Err(why) => {
                    unresolved.push(index);
                    self.report_unresolved(second, index, why);
                }
            }
        }
        let skips_day = self.rules.document.on_unresolved_leg == OnUnresolvedLeg::SkipDay;
        if !unresolved.is_empty() && skips_day {
            self.event(second, "skip_day", None, json!({}));
            return Vec::new();
        }
        for index in unresolved {
            self.note_skipped(second, index);
        }
        for (index, floor) in floored {
            self.wait_for_floor(index, floor, second);
        }
        resolved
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
}

use super::strategy::Strategy;
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::view::{Holds, View};
use serde_json::json;

const MILLIS: u64 = 1_000;

#[derive(Debug, Clone, Default)]
pub(super) struct Unfilled {
    entries: Vec<Decided>,
}

#[derive(Debug, Clone)]
struct Decided {
    second: u64,
    legs: Vec<usize>,
    skipped: Vec<usize>,
}

impl Unfilled {
    fn at(&mut self, second: u64) -> &mut Decided {
        let found = self.entries.iter().position(|entry| entry.second == second);
        let at = found.unwrap_or_else(|| {
            self.entries.push(Decided {
                second,
                legs: Vec::new(),
                skipped: Vec::new(),
            });
            self.entries.len() - 1
        });
        &mut self.entries[at]
    }
}

impl Strategy<'_> {
    fn cancels_after(&self) -> Option<u64> {
        let seconds = self.rules.document.unfilled_entry_cancel_seconds.as_ref();
        seconds.and_then(|seconds| seconds.literal()).map(u64::from)
    }

    pub(super) fn note_entered(&mut self, second: u64, index: usize) {
        if self.cancels_after().is_some() {
            self.unfilled.at(second).legs.push(index);
        }
    }

    pub(super) fn note_skipped(&mut self, second: u64, index: usize) {
        if self.cancels_after().is_some() {
            let entry = self.unfilled.at(second);
            entry.legs.push(index);
            entry.skipped.push(index);
        }
    }

    pub(super) fn cancel_unfilled<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        second: u64,
    ) {
        let Some(after) = self.cancels_after() else {
            return;
        };
        let (due, waiting) = std::mem::take(&mut self.unfilled.entries)
            .into_iter()
            .partition(|entry| second.saturating_sub(entry.second) >= after);
        self.unfilled.entries = waiting;
        for entry in due {
            self.cancel_entry(view, sim, second, after, entry);
        }
    }

    fn cancel_entry<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        second: u64,
        after: u64,
        entry: Decided,
    ) {
        let decided = (entry.second * MILLIS) as i64;
        let filled = |index: usize| {
            sim.fills()
                .iter()
                .any(|fill| fill.leg == index as u16 && fill.opens && fill.decision_ts == decided)
        };
        let unfilled: Vec<usize> = entry
            .legs
            .iter()
            .copied()
            .filter(|index| entry.skipped.contains(index) || !filled(*index))
            .collect();
        let opened = entry
            .legs
            .iter()
            .any(|index| !entry.skipped.contains(index));
        if unfilled.is_empty() || !opened {
            return;
        }
        let mut closed = Vec::new();
        for &index in &entry.legs {
            let leg = index as u16;
            sim.withdraw_for(leg, second, "entry_cancelled");
            if sim.position(leg).is_some() && !sim.has_pending(leg) {
                let _ = sim.exit(view, second, leg, FillReason::Signal);
                closed.push(leg);
            }
            self.legs[index].armed = None;
        }
        let ids = |indices: &[usize]| -> Vec<String> {
            let document = self.rules.document;
            let leg = |index: &usize| document.leg_at(*index).map(|leg| leg.id.clone());
            indices.iter().filter_map(leg).collect()
        };
        let detail = json!({
            "after_seconds": after,
            "legs": ids(&entry.legs),
            "unfilled": ids(&unfilled),
            "closed_legs": closed,
        });
        self.event(second, "entry_cancelled", None, detail);
    }
}

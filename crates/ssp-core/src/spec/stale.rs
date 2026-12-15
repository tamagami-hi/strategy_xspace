use super::strategy::Strategy;
use crate::backtest::matrix::{reads_chain, source_kind};
use crate::backtest::vix::reads_vix;
use crate::view::{Holds, View};
use serde_json::{Value, json};

pub const DECISION_FRAME_MAX_AGE: u64 = 5;
pub const DECISIONS_HELD: &str = "decisions_held";
pub const DECISIONS_RESUMED: &str = "decisions_resumed";
pub const DECISIONS_HELD_TO_CLOSE: &str = "decisions_held_to_close";

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Stale {
    since: Option<u64>,
    held: u64,
}

pub(super) fn stale_sources<D: Holds>(
    view: &View<'_, D>,
    document: &super::document::Document,
    second: u64,
    vix_second: Option<u64>,
) -> Vec<Value> {
    let mut stale = Vec::new();
    let mut note = |source: &str, frame: Option<u64>| {
        let age = frame.map(|frame| second.saturating_sub(frame));
        if let Some(age) = age.filter(|age| *age > DECISION_FRAME_MAX_AGE) {
            stale.push(json!({ "source": source, "age_seconds": age }));
        }
    };
    if view.has_chain() && reads_chain(document) {
        note("chain", view.latest().map(|frame| frame.second()));
    }
    if let Some(kind) = source_kind(document) {
        note(
            kind.folder(),
            view.matrix_latest(kind).map(|frame| frame.second()),
        );
    }
    if reads_vix(document) {
        note("india_vix", vix_second);
    }
    stale
}

impl Strategy<'_> {
    pub(super) fn decides<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        second: u64,
        vix_second: Option<u64>,
    ) -> bool {
        if !super::contracts::fresh(view, self.rules.document, second) {
            return false;
        }
        if self.candle_frames.is_some() {
            return true;
        }
        let stale = stale_sources(view, self.rules.document, second, vix_second);
        if stale.is_empty() {
            self.resume_decisions(second);
            return true;
        }
        if self.stale.since.is_none() {
            self.stale.since = Some(second);
            self.note(second, DECISIONS_HELD, json!({ "sources": stale }));
        }
        self.stale.held += 1;
        false
    }

    fn resume_decisions(&mut self, second: u64) {
        self.end_held(second, DECISIONS_RESUMED);
    }

    pub(super) fn close_held_decisions(&mut self, second: u64) {
        self.end_held(second, DECISIONS_HELD_TO_CLOSE);
    }

    fn end_held(&mut self, second: u64, kind: &str) {
        let Some(since) = self.stale.since.take() else {
            return;
        };
        let held = std::mem::take(&mut self.stale.held);
        let seconds = second.saturating_sub(since);
        self.note(second, kind, json!({ "held": held, "seconds": seconds }));
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/stale.rs"]
mod tests;

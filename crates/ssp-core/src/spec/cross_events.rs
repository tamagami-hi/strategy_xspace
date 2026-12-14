use super::strategy::Strategy;
use crate::expr::CrossFired;
use serde_json::json;

pub const CROSS_FIRED: &str = "cross_fired";

impl Strategy<'_> {
    pub(super) fn note_crosses(&mut self) {
        let Some(mut expressions) = self.expressions() else {
            return;
        };
        let mut fired: Vec<(&'static str, usize, CrossFired)> = Vec::new();
        let entries = expressions.entries.iter_mut().map(|c| &mut c.evaluator);
        drain("entry", entries, &mut fired);
        let exits = expressions.exits.iter_mut().map(|c| &mut c.evaluator);
        drain("exit", exits, &mut fired);
        let levels = expressions.levels.iter_mut();
        drain(
            "level",
            levels.map(|l| &mut l.condition.evaluator),
            &mut fired,
        );
        drop(expressions);
        for (condition, index, cross) in fired {
            let detail = json!({
                "condition": condition,
                "index": index,
                "gap_seconds": cross.gap_seconds,
                "across_unknown": cross.across_unknown,
            });
            self.note(cross.second, CROSS_FIRED, detail);
        }
    }
}

fn drain<'e>(
    condition: &'static str,
    evaluators: impl Iterator<Item = &'e mut crate::expr::Evaluator>,
    fired: &mut Vec<(&'static str, usize, CrossFired)>,
) {
    for (index, evaluator) in evaluators.enumerate() {
        for cross in evaluator.take_fired() {
            fired.push((condition, index, cross));
        }
    }
}

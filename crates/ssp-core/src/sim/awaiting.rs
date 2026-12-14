use super::book::Sim;
use serde_json::json;

const MILLIS: u64 = 1_000;

impl Sim<'_> {
    pub fn awaits(&self, leg: u16, now: u64) -> bool {
        self.pending.iter().any(|waiting| {
            waiting.order.leg == leg
                && waiting.opens
                && waiting.priced.is_none()
                && !waiting.crossed
                && waiting.decided < now
        })
    }

    pub fn withdraw(&mut self, leg: u16, now: u64) {
        self.withdraw_for(leg, now, "entry_condition_false");
    }

    pub fn withdraw_for(&mut self, leg: u16, now: u64, reason: &str) {
        let opening = |waiting: &super::order::Pending| waiting.order.leg == leg && waiting.opens;
        let Some(at) = self.pending.iter().position(opening) else {
            return;
        };
        let withdrawn = self.pending.remove(at);
        let detail = json!({
            "reason": reason,
            "decided_ms": withdrawn.decided * MILLIS,
        });
        self.event(now, "order_withdrawn", Some(&withdrawn.order), detail);
        if !self.fills.iter().any(|fill| fill.opens) {
            let first = self.pending.iter().filter(|waiting| waiting.opens);
            let first = first.map(|waiting| (waiting.decided * MILLIS) as i64).min();
            self.totals.first_entry_ts = first;
        }
    }
}

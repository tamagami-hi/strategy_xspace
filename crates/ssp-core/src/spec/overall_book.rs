use super::document::{CheckOn, OverallRisk};
use super::levels::{action_of, watched};
use super::overall::{Marked, OverallGuard};
use super::strategy::{Moment, Strategy};
use super::watch::fill_second;
use crate::sim::book::Sim;
use crate::sim::quote::{Quotes, walked_side};
use crate::view::{Holds, View};
use serde_json::json;

const CYCLE_PNL_UNKNOWN: &str = "cycle_pnl_unknown";

impl Strategy<'_> {
    pub(super) fn overall_risk<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let Some(risk) = &self.rules.document.overall_risk else {
            return;
        };
        if self.per_side() {
            self.side_risk(view, sim, now, risk);
            return;
        }
        let ended = self.closed_all && self.overall_armed.is_none();
        if ended {
            return;
        }
        let Some(marked) = self.judged_mtm(view, sim, now, risk.check_on) else {
            return;
        };
        let traded = self.legs.iter().any(|leg| leg.first_premium.is_some());
        if traded && !self.closed_all {
            self.judge_overall(view, sim, now, risk, marked);
        }
        self.daily_limit(view, sim, now, risk, marked.mtm);
    }

    fn judge_overall<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        risk: &OverallRisk,
        marked: Marked,
    ) {
        let premium = self.first_premium();
        self.overall.judged = Some((now.second, marked));
        let Some(exit) = self.overall.judge_book(risk, marked, premium) else {
            return;
        };
        self.square_off_crossed(view, sim, now, risk.check_on, (&exit, false));
        self.close_all();
        self.event(now.second, exit.kind, None, exit.detail);
        if let Some(on) = exit.on {
            self.arm_overall(on, now.second);
        }
    }

    fn daily_limit<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        risk: &OverallRisk,
        mtm: i64,
    ) {
        let Some(limit) = OverallGuard::limit(risk, mtm) else {
            return;
        };
        sim.square_off(view, now.second, limit.reason);
        self.close_all();
        self.overall_armed = None;
        self.event(now.second, limit.kind, None, limit.detail);
    }

    pub(super) fn judged_mtm<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &Sim<'_>,
        now: Moment,
        check_on: CheckOn,
    ) -> Option<Marked> {
        if self.cycle_start(now.realised).is_none() {
            self.suspend_for_cycle(now.second, check_on);
            return None;
        }
        let marked = self.marked(view, sim, now, check_on);
        if let Some(since) = self.risk_suspended.filter(|_| marked.is_some()) {
            self.risk_suspended = None;
            let seconds = now.second.saturating_sub(since);
            self.event(
                now.second,
                "overall_risk_resumed",
                None,
                json!({ "seconds": seconds }),
            );
        } else if marked.is_none() && self.risk_suspended.is_none() {
            let unpriced = self.unpriced_legs(view, sim, now.second, check_on);
            if !unpriced.is_empty() {
                self.risk_suspended = Some(now.second);
                let detail = json!({ "legs": unpriced, "check_on": check_on });
                self.event(now.second, "overall_risk_suspended", None, detail);
            }
        }
        marked
    }

    fn suspend_for_cycle(&mut self, second: u64, check_on: CheckOn) {
        if std::mem::replace(&mut self.cycle_unjudged, true) {
            return;
        }
        self.risk_suspended.get_or_insert(second);
        let detail = json!({ "legs": [], "check_on": check_on, "reason": CYCLE_PNL_UNKNOWN });
        self.event(second, "overall_risk_suspended", None, detail);
    }

    fn unpriced_legs<D: Holds>(
        &self,
        view: &View<D>,
        sim: &Sim<'_>,
        second: u64,
        check_on: CheckOn,
    ) -> Vec<String> {
        if matches!(check_on, CheckOn::CandleClose { .. }) {
            return Vec::new();
        }
        sim.positions()
            .iter()
            .filter(|position| {
                let held = walked_side(view, position.side, fill_second(position), second);
                Quotes::held_at(view, &position.instrument, second, held)
                    .and_then(|quote| watched(&quote, check_on, action_of(position.side)))
                    .is_none()
            })
            .filter_map(|position| {
                let leg = self.rules.document.leg_at(usize::from(position.leg))?;
                Some(leg.id.clone())
            })
            .collect()
    }

    pub(super) fn first_premium(&self) -> Option<i128> {
        self.legs
            .iter()
            .filter_map(|leg| leg.first_premium)
            .reduce(|sum, premium| sum + premium)
            .map(i128::abs)
            .filter(|premium| *premium > 0)
    }

    pub(super) fn marked<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &Sim<'_>,
        now: Moment,
        check_on: CheckOn,
    ) -> Option<Marked> {
        if let CheckOn::CandleClose { timeframe } = check_on {
            return self.closed_mtm(view, sim, now, timeframe);
        }
        let mut marked = Marked::starting(self.cycle_start(now.realised)?);
        for index in 0..self.legs.len() {
            let Some(position) = sim.position(index as u16) else {
                continue;
            };
            let held = walked_side(view, position.side, fill_second(position), now.second);
            let quote = Quotes::held_at(view, &position.instrument, now.second, held)?;
            let price = watched(&quote, check_on, action_of(position.side))?;
            marked = marked.add(position, price, self.in_book(position))?;
        }
        Some(marked)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/overall_suspended.rs"]
mod tests;

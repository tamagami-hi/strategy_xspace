use super::books::book_risk;
use super::document::OverallRisk;
use super::overall::OverallGuard;
use super::strategy::{Moment, Strategy};
use crate::sim::book::Sim;
use crate::view::{Holds, View};

impl Strategy<'_> {
    pub(super) fn side_risk<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
        risk: &OverallRisk,
    ) {
        if self.closed_all {
            return;
        }
        let Some(marked) = self.judged_mtm(view, sim, now, risk.check_on) else {
            return;
        };
        let traded = self.legs.iter().any(|leg| leg.first_premium.is_some());
        if traded && !self.side_book.ended {
            let premium = self.first_premium();
            let book = book_risk(&self.side_risks, self.condition_day.side, risk);
            let judged = self.overall.judge_side(now.second, book, marked, premium);
            if let Some(exit) = judged {
                self.square_off_crossed(view, sim, now, risk.check_on, (&exit, true));
                self.end_book();
                self.event(now.second, exit.kind, None, exit.detail);
                if let Some(on) = exit.on {
                    self.arm_overall(on, now.second);
                }
            }
        }
        if let Some(limit) = OverallGuard::limit(risk, marked.mtm) {
            sim.square_off(view, now.second, limit.reason);
            self.close_all();
            self.overall_armed = None;
            self.event(now.second, limit.kind, None, limit.detail);
        }
    }
}

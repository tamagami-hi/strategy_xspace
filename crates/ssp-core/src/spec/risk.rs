use super::document::{CheckOn, Leg, OverallLevel, ReentryOn, SquareOff};
use super::levels::{Bound, breached, watched};
use super::strategy::{Moment, Strategy};
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::sim::quote::Quotes;
use crate::view::{Holds, View};
use serde_json::json;

fn hit(leg: &Leg, entry: i64, price: i64) -> Option<(FillReason, ReentryOn)> {
    let reached = |level: &Option<super::document::LegLevel>, bound| {
        level
            .as_ref()
            .is_some_and(|level| breached(level, bound, leg.action, entry, price))
    };
    if reached(&leg.risk.stop_loss, Bound::Stop) {
        Some((FillReason::StopLoss, ReentryOn::StopLoss))
    } else if reached(&leg.risk.target, Bound::Target) {
        Some((FillReason::Target, ReentryOn::Target))
    } else {
        None
    }
}

impl Strategy<'_> {
    pub(super) fn leg_risk<D: Holds>(&mut self, view: &View<'_, D>, sim: &mut Sim<'_>, t: u64) {
        let document = self.rules.document;
        for (index, leg) in document.legs.iter().enumerate() {
            let id = index as u16;
            if !sim.is_open(id) {
                continue;
            }
            let Some(position) = sim.position(id) else {
                continue;
            };
            let (entry, contract) = (position.entry.fill_price, &position.instrument);
            let price = Quotes::at(view, contract, t)
                .and_then(|quote| watched(&quote, leg.risk.check_on, leg.action));
            let Some((reason, on)) = price.and_then(|price| hit(leg, entry, price)) else {
                continue;
            };
            if let Err(refusal) = sim.exit(view, t, id, reason) {
                let detail = json!({ "refusal": refusal.name() });
                self.event(t, "order_refused", Some(index), detail);
                continue;
            }
            match document.leg_settings.square_off {
                SquareOff::Complete => {
                    sim.square_off(view, t, reason);
                    self.close_all();
                    let detail = json!({ "by": leg.id });
                    self.event(t, "square_off", Some(index), detail);
                    return;
                }
                SquareOff::Partial => self.arm(index, leg, on, t),
            }
        }
    }

    fn arm(&mut self, index: usize, leg: &Leg, on: ReentryOn, t: u64) {
        let Some(reentry) = &leg.reentry else {
            return;
        };
        let limit = reentry.max_count.literal().unwrap_or(0);
        let matches = reentry.on == ReentryOn::Both || reentry.on == on;
        if matches && self.legs[index].reentries < limit {
            self.legs[index].armed = true;
            let named = match on {
                ReentryOn::StopLoss => "stop_loss",
                ReentryOn::Target => "target",
                ReentryOn::Both => "both",
            };
            self.event(t, "re_entry_armed", Some(index), json!({ "on": named }));
        }
    }

    pub(super) fn overall_risk<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let Some(risk) = &self.rules.document.overall_risk else {
            return;
        };
        let Some(OverallLevel::Mtm { value_paise }) = &risk.stop_loss else {
            return;
        };
        let (Some(level), Some(mtm)) = (
            value_paise.literal(),
            self.mtm(view, sim, now, risk.check_on),
        ) else {
            return;
        };
        if mtm <= level && !self.closed_all {
            sim.square_off(view, now.second, FillReason::OverallSl);
            self.close_all();
            self.event(
                now.second,
                "overall_stop",
                None,
                json!({ "mtm_paise": mtm }),
            );
        }
    }

    fn mtm<D: Holds>(
        &self,
        view: &View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
        check_on: CheckOn,
    ) -> Option<i64> {
        let mut total = self.cycle_realised(now.realised)?;
        for (index, leg) in self.rules.document.legs.iter().enumerate() {
            let Some(position) = sim.position(index as u16) else {
                continue;
            };
            let quote = Quotes::at(view, &position.instrument, now.second)?;
            let price = watched(&quote, check_on, leg.action)?;
            total = total.checked_add(position.pnl_at(price)?)?;
        }
        Some(total)
    }
}

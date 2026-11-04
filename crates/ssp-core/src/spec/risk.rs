use super::document::{BreakevenMode, CheckOn, Leg, OverallLevel, ReentryOn, SquareOff};
use super::guard::Breach;
use super::levels::watched;
use super::strategy::{Moment, Strategy};
use super::values::Span;
use super::watch::fill_second;
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::sim::quote::Quotes;
use crate::view::{Holds, View};
use serde_json::json;

impl Strategy<'_> {
    pub(super) fn leg_risk<D: Holds>(&mut self, view: &mut View<'_, D>, sim: &mut Sim<'_>, t: u64) {
        let document = self.rules.document;
        for (index, leg) in document.legs.iter().enumerate() {
            let id = index as u16;
            if !sim.is_open(id) {
                continue;
            }
            let Some(position) = sim.position(id) else {
                continue;
            };
            let (entry, filled) = (position.entry.fill_price, fill_second(position));
            self.legs[index]
                .guard
                .follow(position.entry.fill_id, leg, entry);
            let trailing = leg
                .risk
                .timed_trailing
                .as_ref()
                .and_then(|timed| timed.start_after.literal())
                .is_none_or(|Span(wait)| t.saturating_sub(filled) >= wait);
            let prices = self.prices(view, index, &position.instrument, leg, t, filled);
            let guard = &mut self.legs[index].guard;
            let found = prices
                .into_iter()
                .find_map(|price| guard.judge(leg, entry, price, trailing));
            let (reason, on) = match found {
                None => continue,
                Some(Breach::Stop { moved: false }) => (FillReason::StopLoss, ReentryOn::StopLoss),
                Some(Breach::Stop { moved: true }) => (FillReason::Trail, ReentryOn::StopLoss),
                Some(Breach::Target) => (FillReason::Target, ReentryOn::Target),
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
                SquareOff::Partial => {
                    self.arm(index, leg, on, t);
                    if on == ReentryOn::StopLoss {
                        self.trail_to_breakeven(sim, index, t);
                    }
                }
            }
        }
    }

    fn trail_to_breakeven(&mut self, sim: &Sim<'_>, stopped: usize, t: u64) {
        let document = self.rules.document;
        let Some(setting) = document.leg_settings.trail_to_breakeven else {
            return;
        };
        for (index, leg) in document.legs.iter().enumerate() {
            let id = index as u16;
            let Some(position) = sim.position(id).filter(|_| sim.is_open(id)) else {
                continue;
            };
            if index == stopped {
                continue;
            }
            let entry = position.entry.fill_price;
            let guard = &mut self.legs[index].guard;
            guard.follow(position.entry.fill_id, leg, entry);
            if setting.mode == BreakevenMode::AllLegs || guard.has_stop() {
                guard.move_to_entry(leg.action, entry);
                let detail = json!({ "by": document.legs[stopped].id });
                self.event(t, "trail_to_breakeven", Some(index), detail);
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
        view: &mut View<'_, D>,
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
        &mut self,
        view: &mut View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
        check_on: CheckOn,
    ) -> Option<i64> {
        if let CheckOn::CandleClose { timeframe } = check_on {
            return self.closed_mtm(view, sim, now, timeframe);
        }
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

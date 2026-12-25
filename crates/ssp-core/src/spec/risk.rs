use super::document::{BreakevenMode, ReentryOn, SquareOff};
use super::guard::Breach;
use super::levels::action_of;
use super::strategy::{Moment, Strategy};
use super::values::Span;
use super::watch::{Watch, fill_second, price_at};
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::view::{Holds, View};
use serde_json::json;

pub const EXIT_AWAITS_PRICE: &str = "exit_awaits_price";

impl Strategy<'_> {
    pub(super) fn leg_risk<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let t = now.second;
        let document = self.rules.document;
        for (index, leg) in document.every_leg().enumerate() {
            let id = index as u16;
            if !sim.is_open(id) {
                continue;
            }
            let resolved = self.legs[index].resolved.clone();
            let leg = resolved.as_deref().unwrap_or(leg);
            let Some(position) = sim.position(id) else {
                continue;
            };
            let filled = fill_second(position);
            let action = action_of(position.side);
            let entered = self.entered_of(view, leg, position);
            self.legs[index].guard.follow(entered, &leg.risk);
            let beside = self.reading_at(view, sim, now, leg, position);
            if leg.risk.reads_underlying() {
                self.report_unjudged(view, t, (index, beside.spot));
            }
            let trailing = leg
                .risk
                .timed_trailing
                .as_ref()
                .and_then(|timed| timed.start_after.literal())
                .is_none_or(|Span(wait)| t.saturating_sub(filled) >= wait);
            let watch = Watch {
                index,
                instrument: &position.instrument,
                leg,
                action,
            };
            let prices = self.prices(view, watch, t, filled);
            let unpriced = prices.is_empty() && self.judges_unpriced(watch, t, filled);
            let at_range = self.legs[index].range_stop.is_some_and(|stop| {
                self.breakout
                    .prices
                    .iter()
                    .any(|price| stop.crossed(*price))
            });
            let guard = &mut self.legs[index].guard;
            let judged = if at_range {
                Some(Breach::Stop {
                    moved: false,
                    level: None,
                })
            } else {
                prices.into_iter().find_map(|price| {
                    let reading = beside.with(price);
                    guard.judge(&leg.risk, reading, trailing)
                })
            };
            let awaits = judged.is_none() && unpriced;
            let found = match awaits {
                true => guard.judge_unpriced(&leg.risk, beside.spot, trailing),
                false => judged,
            };
            let (reason, on, level) = match found {
                None => continue,
                Some(Breach::Stop {
                    moved: false,
                    level,
                }) => (FillReason::StopLoss, ReentryOn::StopLoss, level),
                Some(Breach::Stop { moved: true, level }) => {
                    (FillReason::Trail, ReentryOn::StopLoss, level)
                }
                Some(Breach::Target { level }) => (FillReason::Target, ReentryOn::Target, level),
            };
            let waits = awaits && price_at(view, watch, t, filled).is_none();
            let instrument = sim
                .position(id)
                .map(|held| (held.instrument.clone(), held.side));
            let between = instrument.and_then(|(instrument, side)| {
                self.level_crossing(view, (&instrument, side), t, level)
            });
            sim.fill_between(between);
            let exited = sim.exit(view, t, id, reason);
            if exited.is_ok() && document.leg_settings.square_off == SquareOff::Complete {
                sim.square_off(view, t, reason);
            }
            sim.fill_between(None);
            if let Err(refusal) = exited {
                let detail = json!({ "refusal": refusal.name() });
                self.event(t, "order_refused", Some(index), detail);
                continue;
            }
            if waits {
                let detail = json!({ "reason": reason.name(), "spot_paise": beside.spot });
                self.event(t, EXIT_AWAITS_PRICE, Some(index), detail);
            }
            match document.leg_settings.square_off {
                SquareOff::Complete => {
                    self.close_all();
                    let detail = json!({ "by": leg.id });
                    self.event(t, "square_off", Some(index), detail);
                    return;
                }
                SquareOff::Partial => {
                    self.arm(index, leg, on, t);
                    self.open_lazy(sim, index, on, t);
                    if on == ReentryOn::StopLoss {
                        self.trail_to_breakeven(view, sim, index, t);
                    }
                }
            }
        }
    }

    fn trail_to_breakeven<D: Holds>(
        &mut self,
        view: &View<D>,
        sim: &Sim<'_>,
        stopped: usize,
        t: u64,
    ) {
        let document = self.rules.document;
        let Some(setting) = document.leg_settings.trail_to_breakeven else {
            return;
        };
        let by = document.leg_at(stopped).map(|leg| leg.id.as_str());
        for (index, leg) in document.every_leg().enumerate() {
            let id = index as u16;
            let Some(position) = sim.position(id).filter(|_| sim.is_open(id)) else {
                continue;
            };
            if index == stopped {
                continue;
            }
            let resolved = self.legs[index].resolved.clone();
            let leg = resolved.as_deref().unwrap_or(leg);
            let entered = self.entered_of(view, leg, position);
            let guard = &mut self.legs[index].guard;
            guard.follow(entered, &leg.risk);
            if setting.mode == BreakevenMode::AllLegs || guard.has_stop() {
                guard.move_to_entry();
                let detail = json!({ "by": by });
                self.event(t, "trail_to_breakeven", Some(index), detail);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/ohlc_exits.rs"]
mod ohlc_exit_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/underlying_unpriced.rs"]
mod underlying_unpriced_tests;

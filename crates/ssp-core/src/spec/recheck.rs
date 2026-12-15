use super::document::{BreakoutSide, CheckOn, Leg};
use super::levels::{came_back, moved, moved_by, side_of, watched};
use super::reentry::Armed;
use super::run_market::RunMarket;
use super::strategy::{Moment, Strategy};
use crate::expr::Value;
use crate::sim::book::Sim;
use crate::sim::quote::Quotes;
use crate::view::{Holds, View};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Trigger {
    CameBack { first: i64 },
    Moved { noted: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Recheck {
    Condition {
        side: usize,
    },
    Price {
        trigger: Trigger,
        armed: Option<Armed>,
    },
    Overall {
        up: bool,
        noted: i64,
        points: i64,
    },
    Breakout {
        high: i64,
        low: i64,
        side: BreakoutSide,
    },
}

fn judged_price(leg: &Leg) -> bool {
    !matches!(leg.risk.check_on, CheckOn::CandleClose { .. })
}

impl Strategy<'_> {
    pub(super) fn note_recheck(&mut self, sim: &Sim<'_>, index: usize, recheck: Recheck) {
        if self.candle_frames.is_some() && sim.awaits(index as u16, u64::MAX) {
            self.legs[index].recheck = Some(recheck);
        }
    }

    pub fn recheck<D: Holds>(&mut self, view: &View<'_, D>, sim: &mut Sim<'_>, now: Moment) {
        if self.candle_frames.is_none() {
            return;
        }
        let mut failed = Vec::new();
        for index in 0..self.legs.len() {
            let Some(recheck) = self.legs[index].recheck else {
                continue;
            };
            let id = index as u16;
            if !sim.awaits(id, now.second) {
                if !sim.has_pending(id) {
                    self.legs[index].recheck = None;
                }
                continue;
            }
            if self.holds(view, sim, now, index, recheck) == Some(false) {
                failed.push((index, recheck));
            }
        }
        let mut sides = Vec::new();
        for (index, recheck) in failed {
            sim.withdraw(index as u16, now.second);
            self.legs[index].recheck = None;
            self.undo(index, recheck, &mut sides);
        }
    }

    fn holds<D: Holds>(
        &self,
        view: &View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
        index: usize,
        recheck: Recheck,
    ) -> Option<bool> {
        match recheck {
            Recheck::Condition { side } => self.condition_holds(view, sim, now, side),
            Recheck::Price { trigger, armed } => {
                self.price_holds(view, now.second, index, trigger, armed)
            }
            Recheck::Overall { up, noted, points } => {
                let combined = self.combined_at(view, now.second)?;
                Some(moved_by(up, noted, combined, points))
            }
            Recheck::Breakout { high, low, side } => {
                self.breakout_holds(view, now.second, (high, low), side)
            }
        }
    }

    fn condition_holds<D: Holds>(
        &self,
        view: &View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
        side: usize,
    ) -> Option<bool> {
        let expressions = self.expressions()?;
        let mut probe = expressions.entries.get(side)?.clone();
        let market = RunMarket {
            strategy: self,
            view,
            sim,
            now,
            tracks: &probe.tracks,
            previous: &expressions.previous,
            named_vix: &expressions.named_vix,
        };
        probe.evaluator.step(&market, now.second);
        match probe.evaluator.settled(&probe.compared) {
            Value::Bool(holds) => Some(holds),
            _ => None,
        }
    }

    fn price_holds<D: Holds>(
        &self,
        view: &View<'_, D>,
        second: u64,
        index: usize,
        trigger: Trigger,
        armed: Option<Armed>,
    ) -> Option<bool> {
        let leg = self.rules.document.leg_at(index)?;
        let contract = self.legs[index].contract.as_ref()?;
        if !judged_price(leg) {
            return None;
        }
        let action = match trigger {
            Trigger::CameBack { .. } => leg.action,
            Trigger::Moved { .. } => armed.map_or(leg.action, |armed| armed.action(leg)),
        };
        let quote = Quotes::held_at(view, contract, second, side_of(leg.action))?;
        let price = watched(&quote, leg.risk.check_on, action)?;
        match trigger {
            Trigger::CameBack { first } => Some(came_back(leg.action, price, first)),
            Trigger::Moved { noted } => Some(moved(leg.momentum.as_ref()?, noted, price)),
        }
    }

    fn combined_at<D: Holds>(&self, view: &View<'_, D>, second: u64) -> Option<i64> {
        let mut combined = 0i64;
        for (index, leg) in self.rules.document.legs.iter().enumerate() {
            let Some(contract) = self.legs[index].contract.as_ref() else {
                continue;
            };
            if !judged_price(leg) {
                return None;
            }
            let quote = Quotes::held_at(view, contract, second, side_of(leg.action))?;
            let price = watched(&quote, leg.risk.check_on, leg.action)?;
            combined = combined.checked_add(Self::signed(leg.action, price))?;
        }
        Some(combined.abs())
    }

    fn undo(&mut self, index: usize, recheck: Recheck, sides: &mut Vec<usize>) {
        match recheck {
            Recheck::Condition { side } if !sides.contains(&side) => {
                sides.push(side);
                let day = &mut self.condition_day;
                day.entries = day.entries.saturating_sub(1);
                if let Some(count) = day.side_entries.get_mut(side) {
                    *count = count.saturating_sub(1);
                }
            }
            Recheck::Condition { .. } => {}
            Recheck::Price {
                armed: Some(armed), ..
            } => self.rearm(index, armed),
            Recheck::Price { armed: None, .. } | Recheck::Overall { .. } => {
                self.legs[index].entered = false;
            }
            Recheck::Breakout { .. } => self.unfire(index),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/ohlc_recheck.rs"]
mod tests;

use super::document::CheckOn;
use super::levels::ONE;
use super::overall::{Marked, OverallExit};
use super::strategy::{Moment, Strategy};
use crate::results::fills::Side;
use crate::sim::between::Between;
use crate::sim::book::Sim;
use crate::sim::quote::{Instrument, Quotes};
use crate::view::{Holds, View};

impl Strategy<'_> {
    pub(super) fn level_crossing<D: Holds>(
        &self,
        view: &View<'_, D>,
        (instrument, held): (&Instrument, Side),
        second: u64,
        level: Option<i128>,
    ) -> Option<Between> {
        let grid = self.candle_frames?;
        if grid.opens(second) {
            return None;
        }
        let level = level? as f64 / ONE as f64;
        let from = second.checked_sub(grid.point_seconds_at(second))?;
        let before = Quotes::held_at(view, instrument, from, held)?.ltp? as f64;
        let now = Quotes::held_at(view, instrument, second, held)?.ltp? as f64;
        Between::crossing(from, before - level, now - level)
    }

    pub(super) fn square_off_crossed<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
        check_on: CheckOn,
        (exit, book): (&OverallExit, bool),
    ) {
        let between = self.overall_crossing(view, sim, now, check_on, exit.level);
        sim.fill_between(between);
        if book {
            self.square_off_book(view, sim, now.second, exit.reason);
        } else {
            sim.square_off(view, now.second, exit.reason);
        }
        sim.fill_between(None);
    }

    fn overall_crossing<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
        check_on: CheckOn,
        level: Option<i128>,
    ) -> Option<Between> {
        let grid = self.candle_frames?;
        let closes = matches!(check_on, CheckOn::CandleClose { .. });
        if grid.opens(now.second) || closes {
            return None;
        }
        let level = level? as f64 / ONE as f64;
        let from = now.second.checked_sub(grid.point_seconds_at(now.second))?;
        if book_changed_since(sim, from) {
            return None;
        }
        let earlier = Moment {
            second: from,
            ..now
        };
        let base = self.overall.base();
        let gap = |marked: Marked| marked.cycle.saturating_sub(base) as f64 - level;
        let before = gap(self.marked(view, sim, earlier, CheckOn::Ltp)?);
        let after = gap(self.marked(view, sim, now, CheckOn::Ltp)?);
        Between::crossing(from, before, after)
    }
}

fn book_changed_since(sim: &Sim<'_>, from: u64) -> bool {
    let after = i64::try_from(from.saturating_mul(1_000)).unwrap_or(i64::MAX);
    let filled = sim.fills().iter().any(|fill| fill.ts > after);
    let leaving = sim
        .positions()
        .iter()
        .any(|position| sim.has_pending(position.leg));
    filled || leaving
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/ohlc_overall.rs"]
mod ohlc_overall_tests;

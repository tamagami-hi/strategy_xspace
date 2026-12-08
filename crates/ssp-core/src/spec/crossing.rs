use super::document::CheckOn;
use super::levels::ONE;
use super::overall::{Marked, OverallExit};
use super::strategy::{Moment, Strategy};
use crate::candles::path_day::POINT_SECONDS;
use crate::sim::between::Between;
use crate::sim::book::Sim;
use crate::sim::quote::{Instrument, Quotes};
use crate::view::{Holds, View};

const MINUTE: u64 = 60;

impl Strategy<'_> {
    pub(super) fn level_crossing<D: Holds>(
        &self,
        view: &View<'_, D>,
        instrument: &Instrument,
        second: u64,
        level: Option<i128>,
    ) -> Option<Between> {
        let opens = second % MINUTE == POINT_SECONDS;
        if !self.candle_frames || opens {
            return None;
        }
        let level = level? as f64 / ONE as f64;
        let from = second.checked_sub(POINT_SECONDS)?;
        let before = Quotes::at(view, instrument, from)?.ltp? as f64;
        let now = Quotes::at(view, instrument, second)?.ltp? as f64;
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
        let opens = now.second % MINUTE == POINT_SECONDS;
        let closes = matches!(check_on, CheckOn::CandleClose { .. });
        if !self.candle_frames || opens || closes {
            return None;
        }
        let level = level? as f64 / ONE as f64;
        let from = now.second.checked_sub(POINT_SECONDS)?;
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/ohlc_overall.rs"]
mod ohlc_overall_tests;

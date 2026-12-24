use super::day::DayRun;
use super::input::RunError;
use super::matrix::settlement_spots;
use crate::candles::stock_source::OwnSpots;
use crate::clock::sources::Spots;
use crate::results::equity::EquityPoint;
use crate::sim::day::Mark;
use crate::sim::settle::ProxySource;
use crate::view::Holds;
use std::sync::atomic::{AtomicBool, Ordering};

impl<D: Holds + Clone> DayRun<'_, D> {
    pub(super) fn mark_at(&mut self, t: u64, fills_before: usize) -> Mark {
        let mark = self.sim.mark(&self.view, t);
        let realised = self
            .realised_before
            .zip(mark.realised)
            .and_then(|(before, now)| before.checked_add(now));
        if let (Some(realised), Some(unrealised)) = (realised, mark.unrealised) {
            let point = EquityPoint {
                ts: (t * 1000) as i64,
                date: self.day.date(),
                realised,
                unrealised,
                equity: realised.saturating_add(unrealised),
                open_positions: mark.open_positions,
            };
            self.curve.push(point, self.sim.fill_count() > fills_before);
        }
        mark
    }

    pub(super) fn settlement(&mut self, close: u64) -> Result<(Spots, ProxySource), RunError> {
        let document = self.strategy.rules_document();
        let (samples, source) = settlement_spots(&self.view, &self.day, document);
        let Some(own) = self.day.settlement() else {
            return Ok((samples, source));
        };
        match own.spots() {
            Ok(OwnSpots::Read(spots)) => Ok((spots.clone(), source)),
            Ok(OwnSpots::Unknown(why)) => {
                self.strategy.note_spot_unknown(close, why);
                Ok((samples, source))
            }
            Err(error) => Err(RunError::DayFailed {
                date: self.day.date(),
                cause: error.to_string(),
            }),
        }
    }

    pub(super) fn step_closing(&mut self, second: u64, stop: &AtomicBool) -> Result<(), RunError> {
        while self.closing.1 < self.closing.0.len() && self.closing.0[self.closing.1] <= second {
            if stop.load(Ordering::Relaxed) {
                return Err(RunError::Stopped);
            }
            let t = self.closing.0[self.closing.1];
            self.closing.1 += 1;
            self.strategy.exit_late(&mut self.view, &mut self.sim);
            if !self.sim.has_pending_exit() {
                continue;
            }
            self.view.advance(t);
            let fills_before = self.sim.fill_count();
            self.sim.fill_exits(&self.view, t);
            self.mark_at(t, fills_before);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/session_close.rs"]
mod tests;

use super::day::DayRun;
use crate::results::entry_iv::EntryIv;
use crate::spec::strategy::Moment;
use crate::view::Holds;

impl<D: Holds + Clone> DayRun<'_, D> {
    pub(super) fn note_entry_ivs(&mut self, from: usize, now: Moment) {
        let opened: Vec<(u32, i64)> = self.sim.fills()[from..]
            .iter()
            .filter(|fill| fill.opens)
            .map(|fill| (fill.fill_id, fill.ts))
            .collect();
        if opened.is_empty() {
            return;
        }
        let atm_iv = self.strategy.atm_iv_at(&self.view, &self.sim, now);
        for (fill_id, ts) in opened {
            self.sim.note_entry_iv(EntryIv {
                fill_id,
                ts,
                atm_iv,
            });
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/entry_iv.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_entry_iv.rs"]
mod candle_tests;

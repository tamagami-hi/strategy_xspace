use super::bar_close::bar_close;
use super::document::{Instrument, Leg};
use super::strategy::Strategy;
use super::strike::{chain_side, selection_price};
use crate::archive::chain::day::DayColumns;
use crate::candles::names::Timeframe;
use crate::candles::path_day::FrameGrid;
use crate::clock::unix_second;
use crate::sim::quote::Instrument as Contract;
use crate::view::bars::BAR_ORIGIN;
use crate::view::{Holds, Snapshot, View};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub(super) struct BarDecisions {
    grid: FrameGrid,
    judged: u64,
    closing: Option<u64>,
    close: Option<Option<View<Arc<DayColumns>>>>,
}

impl BarDecisions {
    fn of(grid: FrameGrid) -> Self {
        Self {
            grid,
            judged: 0,
            closing: None,
            close: None,
        }
    }

    fn leave(&mut self) {
        self.closing = None;
        self.close = None;
    }
}

impl Strategy<'_> {
    pub fn with_decision_bars(mut self) -> Self {
        let bars = self.rules.document.timing.decide_on_bars;
        let timeframe = bars.and_then(|bars| Timeframe::of_bar(bars.bar()));
        self.decision_bars = timeframe.map(|timeframe| BarDecisions::of(FrameGrid::of(timeframe)));
        self
    }

    pub(super) fn leave_bar_close(&mut self) {
        if let Some(bars) = &mut self.decision_bars {
            bars.leave();
        }
    }

    pub(super) fn reach_bar_close(&mut self, second: u64) {
        let origin = unix_second(self.rules.date, BAR_ORIGIN);
        let Some(bars) = &mut self.decision_bars else {
            return;
        };
        let end = bars.grid.bar_start(second);
        if end > origin && end > bars.judged {
            bars.judged = end;
            bars.closing = Some(end);
        }
    }

    pub(super) fn bar_grid(&self) -> Option<FrameGrid> {
        self.decision_bars.as_ref().map(|bars| bars.grid)
    }

    pub(super) fn judging_bar(&self) -> Option<bool> {
        let bars = self.decision_bars.as_ref()?;
        Some(bars.closing.is_some())
    }

    pub(super) fn closing_grid(&self) -> Option<FrameGrid> {
        let bars = self.decision_bars.as_ref()?;
        bars.closing.map(|_| bars.grid)
    }

    pub(super) fn open_bar_close<D: Holds>(&mut self, view: &View<D>) {
        let Some(bars) = &mut self.decision_bars else {
            return;
        };
        if let (Some(end), None) = (bars.closing, &bars.close) {
            bars.close = Some(bar_close(view, end, bars.grid.bar_seconds()));
        }
    }

    pub(super) fn bar_close_snapshot(&self) -> Option<Option<Snapshot<'_>>> {
        let bars = self.decision_bars.as_ref()?;
        bars.closing?;
        let close = bars.close.as_ref().and_then(Option::as_ref);
        Some(close.and_then(View::latest))
    }

    pub(super) fn bar_price(&self, leg: &Leg, contract: &Contract) -> Option<Option<i64>> {
        let Instrument::Option { side } = leg.instrument else {
            return None;
        };
        let snapshot = self.bar_close_snapshot()?;
        let strike = i64::from(contract.key.strike_paise());
        let price = self.rules.document.selection_price;
        Some(snapshot.and_then(|snapshot| {
            let position = snapshot.position_of(strike)?;
            selection_price(&snapshot, chain_side(side), position, price)
        }))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/decide_on_bars.rs"]
mod tests;

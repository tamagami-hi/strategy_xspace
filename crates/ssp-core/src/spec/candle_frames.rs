use super::strategy::{ENTRY_AT_MAX_DELAY, Strategy};
use crate::candles::iv::{EntryIvForm, IvForm};
use crate::candles::path_day::FrameGrid;

impl Strategy<'_> {
    pub fn with_candle_frames(mut self, grid: FrameGrid) -> Self {
        self.candle_frames = Some(grid);
        self
    }

    pub fn with_candle_iv(mut self, form: IvForm) -> Self {
        self.candle_iv = Some(form);
        self
    }

    pub fn with_entry_iv(mut self, form: Option<EntryIvForm>) -> Self {
        self.entry_iv = form;
        self
    }

    pub(super) fn judges_entries(&self, second: u64) -> bool {
        if let Some(judging) = self.judging_bar() {
            return judging;
        }
        self.judges_every_frame() || self.at_close(second)
    }

    pub(super) fn entry_window(&self) -> u64 {
        if let Some(grid) = self.bar_grid() {
            return grid.bar_seconds();
        }
        self.candle_frames.map_or(ENTRY_AT_MAX_DELAY, |grid| {
            if self.judges_every_frame() {
                grid.point_seconds()
            } else {
                grid.bar_seconds()
            }
        })
    }

    pub(super) fn at_close(&self, second: u64) -> bool {
        self.candle_frames.is_none_or(|grid| grid.closes(second))
    }

    fn judges_every_frame(&self) -> bool {
        let iv_every_frame = self.candle_iv.is_none_or(IvForm::at_every_frame);
        let document = self.rules.document;
        let on_bars = document.timing.decide_on_bars.is_some();
        iv_every_frame && !document.strikes_by_delta() && !on_bars
    }
}

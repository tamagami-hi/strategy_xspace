use super::strategy::{ENTRY_AT_MAX_DELAY, Strategy};
use crate::candles::iv::IvForm;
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

    pub(super) fn judges_entries(&self, second: u64) -> bool {
        self.judges_every_frame() || self.at_close(second)
    }

    pub(super) fn entry_window(&self) -> u64 {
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
        iv_every_frame && !self.rules.document.strikes_by_delta()
    }
}

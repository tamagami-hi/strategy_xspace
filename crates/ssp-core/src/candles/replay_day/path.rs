use super::{CandleReplayDay, SIDES};
use crate::archive::chain::assembly::ChainIdentity;
use crate::archive::chain::columns::Side;
use crate::archive::chain::day::DayColumns;
use crate::candles::frame::Cell;
use crate::candles::path::PathOrder;
use crate::candles::path_day::{FrameGrid, MinuteCells, walked_minutes};

const MILLIS: u64 = 1_000;

impl CandleReplayDay {
    pub fn path_columns(&self, order: PathOrder) -> Option<DayColumns> {
        let chain = self.days.chain()?;
        let identity = ChainIdentity {
            underlying: chain.underlying(),
            date: chain.date(),
            expiry_date: chain.expiry_date(),
            axis_untrusted: chain.axis_untrusted(),
            duplicates: chain.duplicates(),
            refused_frames: chain.refused_frames(),
        };
        let step = self.timeframe.step_seconds();
        let minutes: Vec<MinuteCells<'_>> = (0..self.len())
            .map(|frame| MinuteCells {
                start_ms: (self.second(frame) - step) * MILLIS,
                spot: self.spot(frame),
                vix: self.vix(frame),
                calls: self.side_cells(frame, Side::Call),
                puts: self.side_cells(frame, Side::Put),
            })
            .collect();
        let grid = FrameGrid::of(self.timeframe);
        let walked = walked_minutes(identity, self.strikes(), &minutes, order, grid);
        Some(walked.of_underlying_kind(chain.underlying_kind()))
    }

    fn side_cells(&self, frame: usize, side: Side) -> &[Cell] {
        let first = (frame * SIDES + side as usize) * self.width;
        &self.legs[first..first + self.width]
    }
}

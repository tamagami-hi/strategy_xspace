use super::Checker;
use crate::expr::ast::Expr;
use crate::expr::env::{DataMode, Underlying};
use crate::expr::error::ExprError;
use crate::expr::market::Source;
use crate::expr::program::Timeframe;

const FRAMES_PER_CANDLE: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnCandles {
    NoQuote,
    OptionGreek,
    DailyTable,
    NoOpenInterest,
    FirstPart,
}

impl OnCandles {
    fn reason(self) -> &'static str {
        match self {
            Self::NoQuote => "an ohlc run's candles carry no quote",
            Self::OptionGreek => "an ohlc run works out no option IV or Greek but atm_iv",
            Self::DailyTable => {
                "iv_rank reads the archive's daily table, which an ohlc run does not open"
            }
            Self::NoOpenInterest => "an ohlc run opens no OI or volume",
            Self::FirstPart => "C1's first part reads an index's chain and spot alone",
        }
    }
}

impl Checker<'_> {
    fn on_candles(&self) -> bool {
        self.env.data_mode == Some(DataMode::Ohlc)
    }

    pub(super) fn candles_refuse(&mut self, offset: usize, refused: OnCandles) -> Option<()> {
        if self.on_candles() {
            return self.refuse(ExprError::for_mode(offset, refused.reason()));
        }
        Some(())
    }

    fn frame_seconds(&self) -> u32 {
        self.env.candle_seconds / FRAMES_PER_CANDLE
    }

    pub(super) fn whole_frames(&mut self, offset: usize, seconds: u32) -> Option<()> {
        let frame = self.frame_seconds();
        if self.on_candles() && (frame == 0 || !seconds.is_multiple_of(frame)) {
            let message = format!(
                "an ohlc run steps every {frame} s, so a duration is a whole number of {frame} s frames"
            );
            return self.refuse(ExprError::for_mode(offset, message));
        }
        Some(())
    }

    pub(super) fn bar_on_candles(
        &mut self,
        offset: usize,
        (text, span): (&str, Timeframe),
        source: Source,
    ) -> Option<()> {
        let run = self.env.candle_seconds;
        if !self.on_candles() || run == 0 {
            return Some(());
        }
        let bars = format!(
            "bar(…, \"{text}\") is not a whole number of an ohlc run's {}m bars",
            run / 60
        );
        let message = match span {
            Timeframe::Day
                if source == Source::Spot && self.env.underlying == Underlying::Index =>
            {
                return Some(());
            }
            Timeframe::Day => format!(
                "bar(…, \"{text}\"): on candles a daily bar is an index's spot alone (SPEC-43)"
            ),
            Timeframe::Minutes(minutes) if (u32::from(minutes) * 60).is_multiple_of(run) => {
                return Some(());
            }
            Timeframe::Minutes(_) => format!("{bars}, from which it is built"),
        };
        self.refuse(ExprError::for_mode(offset, message))
    }

    pub(super) fn previous_frame(&self, span: &Expr) -> Option<u32> {
        let seconds = self.written_seconds(span)?;
        let frame = self.frame_seconds();
        let within_a_frame = self.on_candles() && (1..frame).contains(&seconds);
        within_a_frame.then_some(frame)
    }

    pub(super) fn run_samples(&mut self, offset: usize, seconds: u32) -> Option<usize> {
        if !self.on_candles() {
            return Some(seconds as usize);
        }
        let frame = self.frame_seconds();
        if frame > 0 && seconds.is_multiple_of(frame) {
            return Some((seconds / frame) as usize);
        }
        let message = format!(
            "a length of {seconds} s is not a whole number of an ohlc run's {frame} s frames"
        );
        self.refuse(ExprError::for_mode(offset, message))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/ohlc_mode.rs"]
mod tests;

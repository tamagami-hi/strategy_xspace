use super::Checker;
use crate::expr::env::DataMode;
use crate::expr::error::ExprError;

const FRAME_SECONDS: u32 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnCandles {
    NoQuote,
    OptionGreek,
    DailyTable,
    NoOpenInterest,
    Vwap,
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
            Self::Vwap => "a VWAP on candles waits for the operator's answer (Q-97)",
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

    pub(super) fn whole_frames(&mut self, offset: usize, seconds: u32) -> Option<()> {
        if self.on_candles() && !seconds.is_multiple_of(FRAME_SECONDS) {
            let message =
                "an ohlc run steps every 15 s, so a duration is a whole number of 15 s frames";
            return self.refuse(ExprError::for_mode(offset, message));
        }
        Some(())
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/ohlc_mode.rs"]
mod tests;

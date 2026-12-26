use crate::candles::read::CandleDay;
use time::Date;

const STEP: f64 = 5.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Pivots {
    pub session: Date,
    pub levels: Vec<(&'static str, f64)>,
}

pub fn to_the_step(paise: f64) -> i64 {
    ((paise / STEP).round() * STEP) as i64
}

impl Pivots {
    pub fn of(session: Date, [high, low, close]: [f64; 3]) -> Self {
        let middle = (high + low + close) / 3.0;
        let half = (high + low) / 2.0;
        let other = 2.0 * middle - half;
        let range = high - low;
        Self {
            session,
            levels: vec![
                ("S3", low - 2.0 * (high - middle)),
                ("S2", middle - range),
                ("S1", 2.0 * middle - high),
                ("low", low),
                ("close", close),
                ("central_lower", half.min(other)),
                ("P", middle),
                ("central_upper", half.max(other)),
                ("high", high),
                ("R1", 2.0 * middle - low),
                ("R2", middle + range),
                ("R3", high + 2.0 * (middle - low)),
            ],
        }
    }

    pub fn of_day(session: Date, day: &CandleDay) -> Option<Self> {
        let cells = day.reading.frames.iter();
        let cells = cells.filter_map(|frame| frame.cells.first());
        let (mut high, mut low, mut close) = (f64::NEG_INFINITY, f64::INFINITY, None);
        for cell in cells {
            for level in [cell.high(), cell.low()].into_iter().flatten() {
                if level > 0 {
                    (high, low) = (high.max(level as f64), low.min(level as f64));
                }
            }
            close = cell.close().filter(|close| *close > 0).or(close);
        }
        let close = close.filter(|_| high >= low)?;
        Some(Self::of(session, [high, low, close as f64]))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/pivots.rs"]
mod tests;

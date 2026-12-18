use crate::archive::chain::columns::Side;
use crate::candles::frame::Cell;
use crate::candles::read::ChainDay;
use std::mem::size_of;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CloseValues {
    closes: Vec<u64>,
    strikes: Vec<i64>,
    calls: Vec<Option<f64>>,
    puts: Vec<Option<f64>>,
}

impl CloseValues {
    pub fn of(
        day: &ChainDay,
        close_of: impl Fn(usize) -> u64,
        value: impl Fn(&Cell) -> Option<f64>,
    ) -> Self {
        let frames = &day.reading.frames;
        Self {
            closes: (0..frames.len()).map(close_of).collect(),
            strikes: frames
                .first()
                .map(|frame| frame.strikes.clone())
                .unwrap_or_default(),
            calls: frames
                .iter()
                .flat_map(|frame| frame.calls.iter().map(&value))
                .collect(),
            puts: frames
                .iter()
                .flat_map(|frame| frame.puts.iter().map(&value))
                .collect(),
        }
    }

    pub fn at(&self, second: u64, strike_paise: i64, side: Side) -> Option<f64> {
        let frame = self.closes.binary_search(&second).ok()?;
        let position = self
            .strikes
            .iter()
            .position(|strike| *strike == strike_paise)?;
        let cells = match side {
            Side::Call => &self.calls,
            Side::Put => &self.puts,
        };
        cells
            .get(frame * self.strikes.len() + position)
            .copied()
            .flatten()
    }

    pub fn heap_bytes(&self) -> usize {
        (self.closes.len() + self.strikes.len()) * size_of::<u64>()
            + (self.calls.len() + self.puts.len()) * size_of::<Option<f64>>()
    }
}

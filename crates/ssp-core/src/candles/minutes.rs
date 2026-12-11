use crate::archive::chain::columns::Side;
use crate::candles::frame::Cell;
use crate::candles::read::ChainDay;
use crate::view::nearest_strike;
use crate::view::straddle_vwap::StraddleOf;
use crate::view::vwap::{Bar, Stamp, bar_stamps};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Traded {
    close: Option<i64>,
    volume: Option<u64>,
}

impl Traded {
    fn of(cell: &Cell) -> Self {
        Self {
            close: cell.close(),
            volume: cell.volume(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandleMinutes {
    closes: Vec<u64>,
    spots: Vec<Option<i64>>,
    strikes: Vec<i64>,
    calls: Vec<Traded>,
    puts: Vec<Traded>,
}

impl CandleMinutes {
    pub fn of(day: &ChainDay) -> Self {
        let frames = &day.reading.frames;
        let cells = |of: fn(&_) -> &Vec<Cell>| {
            frames
                .iter()
                .flat_map(|frame| of(frame).iter().map(Traded::of))
                .collect()
        };
        Self {
            closes: (0..frames.len())
                .map(|frame| day.close_second(frame))
                .collect(),
            spots: frames.iter().map(|frame| frame.spot.close()).collect(),
            strikes: frames
                .first()
                .map(|frame| frame.strikes.clone())
                .unwrap_or_default(),
            calls: cells(|frame| &frame.calls),
            puts: cells(|frame| &frame.puts),
        }
    }

    pub fn heap_bytes(&self) -> usize {
        (self.closes.len() + self.strikes.len()) * size_of::<u64>()
            + self.spots.len() * size_of::<Option<i64>>()
            + (self.calls.len() + self.puts.len()) * size_of::<Traded>()
    }

    fn traded(&self, minute: usize, side: Side, strike: i64) -> Option<Traded> {
        let position = self.strikes.binary_search(&strike).ok()?;
        let cells = match side {
            Side::Call => &self.calls,
            Side::Put => &self.puts,
        };
        cells.get(minute * self.strikes.len() + position).copied()
    }

    fn strike_at(&self, minute: usize, of: StraddleOf) -> Option<i64> {
        match of {
            StraddleOf::Strike(strike) => Some(strike),
            StraddleOf::Atm => {
                let spot = self.spots[minute]?;
                nearest_strike(&self.strikes, spot).map(|position| self.strikes[position])
            }
        }
    }

    fn bars(&self, bar: impl Fn(usize) -> (Option<i64>, Option<u64>)) -> Vec<Stamp> {
        bar_stamps(self.closes.iter().enumerate().map(|(minute, end)| {
            let (price, weight) = bar(minute);
            Bar {
                end: *end,
                price,
                weight: weight.unwrap_or_default(),
            }
        }))
    }

    pub fn option_stamps(&self, side: Side, strike: i64) -> Vec<Stamp> {
        self.bars(|minute| {
            self.traded(minute, side, strike)
                .map_or((None, None), |leg| (leg.close, leg.volume))
        })
    }

    pub fn straddle_stamps(&self, of: StraddleOf) -> Vec<Stamp> {
        self.bars(|minute| {
            let legs = self.strike_at(minute, of).and_then(|strike| {
                Some((
                    self.traded(minute, Side::Call, strike)?,
                    self.traded(minute, Side::Put, strike)?,
                ))
            });
            let Some((call, put)) = legs else {
                return (None, None);
            };
            let price = call.close.zip(put.close).map(|(call, put)| call + put);
            let weight = call.volume.zip(put.volume).map(|(call, put)| call.min(put));
            (price, weight)
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/minutes.rs"]
mod tests;

use crate::archive::chain::columns::Side;
use crate::candles::frame::Cell;
use crate::candles::read::ChainDay;
use crate::view::atm::atm_of;
use crate::view::straddle_vwap::StraddleOf;
use crate::view::vwap::{Bar, Stamp, bar_stamps};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Traded {
    pub close: Option<i64>,
    pub volume: Option<u64>,
}

impl Traded {
    pub fn of(cell: &Cell) -> Self {
        Self {
            close: cell.close(),
            volume: cell.volume(),
        }
    }
}

pub fn straddle_bar(
    end: u64,
    strikes: &[i64],
    spot: Option<i64>,
    of: StraddleOf,
    leg: impl Fn(Side, usize) -> Option<Traded>,
) -> Bar {
    let position = match of {
        StraddleOf::Strike(strike) => strikes.binary_search(&strike).ok(),
        StraddleOf::Atm => spot.and_then(|spot| atm_of(strikes, spot).ok()),
    };
    let legs =
        position.and_then(|position| Some((leg(Side::Call, position)?, leg(Side::Put, position)?)));
    let (price, weight) = legs.map_or((None, None), |(call, put)| {
        (
            call.close.zip(put.close).map(|(call, put)| call + put),
            call.volume.zip(put.volume).map(|(call, put)| call.min(put)),
        )
    });
    Bar {
        end,
        price,
        weight: weight.unwrap_or_default(),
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

    fn cells(&self, side: Side) -> &[Traded] {
        match side {
            Side::Call => &self.calls,
            Side::Put => &self.puts,
        }
    }

    fn traded(&self, minute: usize, side: Side, position: usize) -> Option<Traded> {
        self.cells(side)
            .get(minute * self.strikes.len() + position)
            .copied()
    }

    fn stamps(&self, bar: impl Fn(usize, u64) -> Bar) -> Vec<Stamp> {
        bar_stamps(
            self.closes
                .iter()
                .enumerate()
                .map(|(minute, end)| bar(minute, *end)),
        )
    }

    pub fn option_volumes(&self, side: Side, strike: i64) -> Vec<(u64, Option<u64>)> {
        let position = self.strikes.binary_search(&strike).ok();
        let traded = |minute| position.and_then(|position| self.traded(minute, side, position));
        self.closes
            .iter()
            .enumerate()
            .map(|(minute, end)| {
                let volume = traded(minute).and_then(|leg| match leg.close {
                    Some(_) => leg.volume,
                    None => Some(0),
                });
                (*end, volume)
            })
            .collect()
    }

    pub fn option_stamps(&self, side: Side, strike: i64) -> Vec<Stamp> {
        let position = self.strikes.binary_search(&strike).ok();
        self.stamps(|minute, end| {
            let leg = position.and_then(|position| self.traded(minute, side, position));
            Bar {
                end,
                price: leg.and_then(|leg| leg.close),
                weight: leg.and_then(|leg| leg.volume).unwrap_or_default(),
            }
        })
    }

    pub fn straddle_stamps(&self, of: StraddleOf) -> Vec<Stamp> {
        self.stamps(|minute, end| {
            straddle_bar(
                end,
                &self.strikes,
                self.spots[minute],
                of,
                |side, position| self.traded(minute, side, position),
            )
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/minutes.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/minutes_per_second.rs"]
mod per_second_tests;

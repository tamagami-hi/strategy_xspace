use crate::archive::chain::day::DayColumns;
use crate::view::{Holds, View};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Speed {
    One = 1,
    Two = 2,
    Five = 5,
    Ten = 10,
    Thirty = 30,
    Sixty = 60,
}

impl Speed {
    pub const ALL: [Self; 6] = [
        Self::One,
        Self::Two,
        Self::Five,
        Self::Ten,
        Self::Thirty,
        Self::Sixty,
    ];
    pub fn multiplier(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReplayError {
    #[error("replay speed {0} is not one of 1, 2, 5, 10, 30, 60")]
    Speed(u8),
    #[error("the day has no captured source frames")]
    NoFrames,
    #[error("second {second} is outside the replay day {first}..={last}")]
    OutsideDay { second: u64, first: u64, last: u64 },
    #[error("pause the replay before stepping")]
    Playing,
}

impl TryFrom<u8> for Speed {
    type Error = ReplayError;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::ALL
            .into_iter()
            .find(|speed| speed.multiplier() == value)
            .ok_or(ReplayError::Speed(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moved {
    from: u64,
    to: u64,
}

impl Moved {
    pub fn from(self) -> u64 {
        self.from
    }
    pub fn to(self) -> u64 {
        self.to
    }
    pub fn backwards(self) -> bool {
        self.to < self.from
    }
}

#[derive(Debug)]
pub struct Replay<'r, D = Arc<DayColumns>> {
    view: View<'r, D>,
    first: u64,
    last: u64,
    second: u64,
    speed: Speed,
    playing: bool,
    fraction: u128,
}

impl<'r, D: Holds> Replay<'r, D> {
    pub fn new(mut view: View<'r, D>) -> Result<Self, ReplayError> {
        let (first, last) = view.bounds().ok_or(ReplayError::NoFrames)?;
        view.advance(first);
        Ok(Self {
            view,
            first,
            last,
            second: first,
            speed: Speed::One,
            playing: false,
            fraction: 0,
        })
    }

    pub fn view(&self) -> &View<'r, D> {
        &self.view
    }
    pub fn first(&self) -> u64 {
        self.first
    }
    pub fn last(&self) -> u64 {
        self.last
    }
    pub fn second(&self) -> u64 {
        self.second
    }
    pub fn speed(&self) -> Speed {
        self.speed
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn play(&mut self) {
        self.playing = self.second < self.last;
    }
    pub fn pause(&mut self) {
        self.playing = false;
    }
    pub fn set_speed(&mut self, speed: Speed) {
        self.speed = speed;
    }

    pub fn seek(&mut self, second: u64) -> Result<Moved, ReplayError> {
        if second < self.first || second > self.last {
            return Err(ReplayError::OutsideDay {
                second,
                first: self.first,
                last: self.last,
            });
        }
        self.fraction = 0;
        Ok(self.move_to(second))
    }

    pub fn step(&mut self) -> Result<Option<Moved>, ReplayError> {
        if self.playing {
            return Err(ReplayError::Playing);
        }
        if self.second == self.last {
            return Ok(None);
        }
        self.seek(self.second + 1).map(Some)
    }

    pub fn tick(&mut self, elapsed: Duration) -> Option<Moved> {
        if !self.playing {
            return None;
        }
        let nanos = self.fraction + elapsed.as_nanos() * u128::from(self.speed.multiplier());
        let seconds = nanos / 1_000_000_000;
        self.fraction = nanos % 1_000_000_000;
        if seconds == 0 {
            return None;
        }
        let advance = seconds.min(u128::from(self.last - self.second)) as u64;
        Some(self.move_to(self.second + advance))
    }

    fn move_to(&mut self, second: u64) -> Moved {
        let moved = Moved {
            from: self.second,
            to: second,
        };
        self.second = second;
        self.view.advance(second);
        if second == self.last {
            self.playing = false;
            self.fraction = 0;
        }
        moved
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/clock/replay.rs"]
mod tests;

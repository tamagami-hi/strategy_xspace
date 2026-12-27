use crate::live::day::RunningDay;
use crate::live::recorder::{Asked, Recorder, RecorderError};
use std::path::PathBuf;

pub struct Followed {
    recorder: Recorder,
    day: Option<RunningDay>,
}

impl Followed {
    pub fn of(running: PathBuf, asked: Asked) -> Self {
        Self {
            recorder: Recorder::of(running, asked),
            day: None,
        }
    }

    pub fn day(&self) -> Option<&RunningDay> {
        self.day.as_ref()
    }

    pub fn recorder(&self) -> &Recorder {
        &self.recorder
    }

    pub fn take_in(&mut self, now: u64) -> Result<usize, RecorderError> {
        let minutes = self.recorder.read_on(now)?;
        let Some(of) = self.recorder.day() else {
            return Ok(0);
        };
        let day = self.day.get_or_insert_with(|| RunningDay::begun(*of));
        if day.of().expiry != of.expiry {
            return Err(RecorderError::TwoExpiries(day.of().expiry, of.expiry));
        }
        Ok(minutes
            .into_iter()
            .filter_map(|minute| day.add(minute).then_some(()))
            .count())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/followed.rs"]
mod tests;

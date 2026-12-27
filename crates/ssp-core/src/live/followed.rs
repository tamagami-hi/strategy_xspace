use crate::live::day::{DayOf, RunningDay};
use crate::live::minute::Minute;
use crate::live::recorder::{Asked, Recorder, RecorderError};
use std::collections::BTreeMap;
use std::path::PathBuf;

const THE_LINE_GOES_FIRST_FOR: u64 = 5;

pub struct Followed {
    recorder: Option<Recorder>,
    day: Option<RunningDay>,
    waiting: BTreeMap<u64, Minute>,
}

fn joined(day: &mut Option<RunningDay>, of: &DayOf) -> Result<(), RecorderError> {
    let held = day.get_or_insert_with(|| RunningDay::begun(*of)).of();
    match held.expiry == of.expiry {
        true => Ok(()),
        false => Err(RecorderError::TwoExpiries(held.expiry, of.expiry)),
    }
}

impl Followed {
    pub fn of(running: Option<PathBuf>, asked: Asked) -> Self {
        Self {
            recorder: running.map(|running| Recorder::of(running, asked)),
            day: None,
            waiting: BTreeMap::new(),
        }
    }

    pub fn day(&self) -> Option<&RunningDay> {
        self.day.as_ref()
    }

    pub fn recorder(&self) -> Option<&Recorder> {
        self.recorder.as_ref()
    }

    fn add(&mut self, minutes: impl IntoIterator<Item = Minute>) -> usize {
        let Some(day) = &mut self.day else {
            return 0;
        };
        let added = minutes.into_iter().map(|minute| day.add(minute));
        added.filter(|is_new| *is_new).count()
    }

    pub fn take_line(&mut self, of: &DayOf, minutes: Vec<Minute>) -> Result<usize, RecorderError> {
        joined(&mut self.day, of)?;
        Ok(self.add(minutes))
    }

    pub fn take_in(&mut self, now: u64, line_stands: bool) -> Result<usize, RecorderError> {
        let Some(recorder) = &mut self.recorder else {
            return Ok(0);
        };
        let read = recorder.read_on(now);
        if let Some(of) = recorder.day() {
            joined(&mut self.day, of)?;
        }
        let (minutes, trouble) = match read {
            Ok(minutes) => (minutes, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        let minutes = minutes.into_iter().map(|minute| (minute.ends, minute));
        self.waiting.extend(minutes);
        let later = match line_stands {
            true => self
                .waiting
                .split_off(&((now + 1).saturating_sub(THE_LINE_GOES_FIRST_FOR))),
            false => BTreeMap::new(),
        };
        let due = std::mem::replace(&mut self.waiting, later);
        let added = self.add(due.into_values());
        trouble.map_or(Ok(added), Err)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/followed.rs"]
mod tests;

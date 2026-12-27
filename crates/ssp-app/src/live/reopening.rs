use std::collections::VecDeque;
use time::{Duration, OffsetDateTime};

const MOST_AN_HOUR: usize = 10;
const LONGEST_PAUSE: Duration = Duration::minutes(1);
const STOOD_WELL: Duration = Duration::minutes(1);

#[derive(Debug, Default)]
pub struct Reopening {
    opened: VecDeque<OffsetDateTime>,
    lost: u32,
}

impl Reopening {
    pub fn opens(&mut self, now: OffsetDateTime) {
        let an_hour_ago = now - Duration::hours(1);
        self.opened.retain(|opened| *opened > an_hour_ago);
        self.opened.push_back(now);
    }

    pub fn after_a_loss(&mut self, now: OffsetDateTime) -> OffsetDateTime {
        let stood_well = |opened: &OffsetDateTime| now - *opened >= STOOD_WELL;
        self.lost = match self.opened.back().is_some_and(stood_well) {
            true => 1,
            false => self.lost.saturating_add(1),
        };
        let doubled = 1_i64.checked_shl(self.lost - 1).unwrap_or(i64::MAX);
        let pause = Duration::seconds(doubled.clamp(1, LONGEST_PAUSE.whole_seconds()));
        let tenth = self.opened.iter().rev().nth(MOST_AN_HOUR - 1);
        let room = tenth.map_or(now, |opened| *opened + Duration::hours(1));
        room.max(now + pause)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/reopening.rs"]
mod tests;

use crate::jobs::runner::ARCHIVE_POLL;
use time::{Date, OffsetDateTime};

#[derive(Debug, Default)]
pub struct Watch {
    listed_at: Option<OffsetDateTime>,
    date: Option<Date>,
    files: usize,
}

impl Watch {
    pub fn due(&self, now: OffsetDateTime) -> bool {
        self.listed_at.is_none_or(|at| now - at >= ARCHIVE_POLL)
    }

    pub fn grew(&mut self, date: Date, files: usize, now: OffsetDateTime) -> bool {
        self.listed_at = Some(now);
        if self.date != Some(date) {
            self.date = Some(date);
            self.files = 0;
        }
        let grew = files > self.files;
        self.files = self.files.max(files);
        grew
    }
}

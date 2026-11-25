use super::address::Origin;
use super::{Feed, FeedError};
use crate::archive::layout::{INDICES, Underlying, list_chain_days, list_matrix_days};
use crate::calendar::days::IndexDay;
use crate::store::publication::Catalog;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayRow {
    pub date: Date,
    pub seconds: Option<u64>,
    pub expiry: Option<Date>,
    pub in_store: bool,
    pub axis_untrusted: bool,
}

impl Feed {
    pub fn days(&self, origin: Origin, from: Date, to: Date) -> Result<Vec<DayRow>, FeedError> {
        let listed = |error: std::io::Error| FeedError::Internal(error.to_string());
        let within = |date: &Date| (from..=to).contains(date);
        let days: Vec<(Date, Option<Date>, bool)> = match origin {
            Origin::Chain(underlying) if !self.holds_chain_of(underlying) => Vec::new(),
            Origin::Chain(underlying) => list_chain_days(&self.archive, Some(underlying))
                .map_err(listed)?
                .days
                .into_iter()
                .filter(|files| within(&files.date))
                .map(IndexDay::read)
                .map(|day| (day.files.date, day.expiry_date(), day.axis_untrusted()))
                .collect(),
            Origin::Matrix(kind) => list_matrix_days(&self.archive, kind)
                .map_err(listed)?
                .days
                .into_iter()
                .filter(|files| within(&files.date))
                .map(|files| (files.date, None, false))
                .collect(),
        };
        Ok(days
            .into_iter()
            .map(|(date, expiry, axis_untrusted)| {
                let seconds = self.stored_frames(origin, date);
                DayRow {
                    date,
                    seconds,
                    expiry,
                    in_store: seconds.is_some(),
                    axis_untrusted,
                }
            })
            .collect())
    }

    fn holds_chain_of(&self, underlying: Underlying) -> bool {
        let indices = self.archive.join(INDICES);
        !indices.is_dir() || indices.join(underlying.name()).is_dir()
    }

    pub fn stored_days(&self) -> Option<usize> {
        let store = self.store.as_ref()?;
        let catalog = Catalog::open(&store.cache, store.limit).ok()?;
        catalog.days().ok().map(|days| days.len())
    }

    fn stored_frames(&self, origin: Origin, date: Date) -> Option<u64> {
        let store = self.store.as_ref()?;
        let catalog = Catalog::open(&store.cache, store.limit).ok()?;
        let located = catalog
            .locate(date, &origin.qualifier(), &self.archive, true)
            .ok()??;
        Some(located.manifest.frames)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/days.rs"]
mod tests;

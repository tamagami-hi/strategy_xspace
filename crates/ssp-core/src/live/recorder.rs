use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::scan::ChainFormat;
use crate::archive::layout::{Underlying, running_files};
use crate::archive::tail::{Tail, TailError};
use crate::live::cutting::Cutting;
use crate::live::day::DayOf;
use crate::live::minute::{Minute, Source};
use crate::live::quotes::Quotes;
use crate::live::rows::{Newest, Row};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use time::Date;

const STOPPED_AFTER: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecorderError {
    #[error("the recorder has no file of the day")]
    NotThere,
    #[error("the recorder's folder cannot be listed: {0}")]
    Unlisted(String),
    #[error(transparent)]
    Tail(#[from] TailError),
    #[error("the recorder's files name two expiries: {0} and {1}")]
    TwoExpiries(Date, Date),
}

impl RecorderError {
    pub fn name(&self) -> &'static str {
        match self {
            Self::NotThere | Self::Tail(TailError::Vanished(_)) => "not_there",
            Self::Unlisted(_) => "unlisted",
            Self::Tail(TailError::Replaced(_)) => "replaced",
            Self::Tail(TailError::NotARecord { .. }) => "not_a_record",
            Self::Tail(TailError::Refused { .. }) => "refused",
            Self::TwoExpiries(..) => "two_expiries",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    pub underlying: Underlying,
    pub date: Date,
    pub open: u64,
    pub close: u64,
}

pub struct Recorder {
    root: PathBuf,
    asked: Asked,
    tails: Vec<Tail<ChainFormat>>,
    of: Option<DayOf>,
    cutting: Cutting,
    axis: Option<Arc<[i64]>>,
}

impl Recorder {
    pub fn of(root: PathBuf, asked: Asked) -> Self {
        Self {
            root,
            asked,
            tails: Vec::new(),
            of: None,
            cutting: Cutting::of(Source::Recorder),
            axis: None,
        }
    }

    pub fn day(&self) -> Option<&DayOf> {
        self.of.as_ref()
    }

    pub fn newest(&self) -> Option<Newest> {
        self.cutting.newest()
    }

    pub fn quotes(&self) -> Option<Quotes> {
        let (of, row) = self.of.zip(self.cutting.newest_row())?;
        Some(Quotes::of_row(of.expiry, row))
    }

    pub fn refused_frames(&self) -> u64 {
        self.tails.iter().map(Tail::refused_frames).sum()
    }

    pub fn late_rows(&self) -> u64 {
        self.cutting.late_rows()
    }

    fn found(&mut self) -> Result<(), RecorderError> {
        let Asked {
            underlying, date, ..
        } = self.asked;
        let files = match running_files(&self.root, underlying, date) {
            Ok(files) => files,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Err(RecorderError::NotThere);
            }
            Err(error) => return Err(RecorderError::Unlisted(error.to_string())),
        };
        let known = self.tails.iter().map(Tail::file);
        if files.is_empty() || !known.eq(files.iter().take(self.tails.len())) {
            return Err(RecorderError::NotThere);
        }
        let format = || ChainFormat { underlying, date };
        let new = files.into_iter().skip(self.tails.len());
        self.tails.extend(new.map(|file| Tail::of(file, format())));
        Ok(())
    }

    fn read_what_is_new(&mut self) -> Result<(), RecorderError> {
        self.found()?;
        let Asked {
            underlying,
            date,
            open,
            close,
        } = self.asked;
        let mut trouble = None;
        for tail in &mut self.tails {
            let segment = tail.file().segment;
            let (of, cutting, axis) = (&mut self.of, &mut self.cutting, &mut self.axis);
            let mut other = None;
            let read = tail.read_on(&mut |entry, payload, header| {
                let day = of.get_or_insert(DayOf {
                    underlying,
                    date,
                    expiry: header.expiry_date,
                    open,
                    close,
                });
                if day.expiry != header.expiry_date {
                    other = Some(RecorderError::TwoExpiries(day.expiry, header.expiry_date));
                    return;
                }
                let frame = ChainFrame::validated(payload, header, entry.width);
                if !cutting.wants(day, frame.second()) {
                    return;
                }
                let row = Row::of_frame(&frame, axis.as_ref());
                *axis = Some(Arc::clone(&row.strikes));
                let order = (entry.timestamp_ms, segment, entry.offset);
                cutting.take(day, order, row);
            });
            match read {
                Err(error @ TailError::NotARecord { .. }) => trouble = Some(error),
                read => read?,
            }
            other.map_or(Ok(()), Err)?;
        }
        trouble.map_or(Ok(()), |error| Err(error.into()))
    }

    pub fn read_on(&mut self, now: u64) -> Result<Vec<Minute>, RecorderError> {
        if let Err(error) = self.read_what_is_new() {
            let RecorderError::Tail(TailError::Replaced(_)) = error else {
                return Err(error);
            };
            *self = Self::of(self.root.clone(), self.asked);
            self.read_what_is_new()?;
        }
        if let Some(of) = &self.of {
            self.cutting
                .cut_what_is_over(of, now.saturating_sub(STOPPED_AFTER));
        }
        Ok(self.cutting.made())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/recorder.rs"]
mod tests;

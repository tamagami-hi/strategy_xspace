use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::scan::ChainFormat;
use crate::archive::layout::{Underlying, running_files};
use crate::archive::tail::{Tail, TailError};
use crate::live::day::DayOf;
use crate::live::minute::Minute;
use crate::live::rows::Row;
use crate::whatif::spot::MINUTE;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use time::Date;

const OUT_OF_ORDER: u64 = MINUTE;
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

type Order = (u64, u32, u64);

#[derive(Default)]
struct Cutting {
    rows: BTreeMap<u64, (Order, Row)>,
    before: Option<Row>,
    axis: Option<Arc<[i64]>>,
    cut_until: u64,
    late_rows: u64,
    made: Vec<Minute>,
}

impl Cutting {
    fn take(&mut self, of: &DayOf, order: Order, frame: &ChainFrame<'_>) {
        let second = frame.second();
        if second < of.open || second > of.close {
            return;
        }
        if second < self.cut_until {
            self.late_rows += 1;
            return;
        }
        let row = Row::of_frame(frame, self.axis.as_ref());
        self.axis = Some(Arc::clone(&row.strikes));
        let is_older = |held: &(Order, Row)| held.0 > order;
        if !self.rows.get(&second).is_some_and(is_older) {
            self.rows.insert(second, (order, row));
        }
        self.cut(of, second.saturating_sub(OUT_OF_ORDER));
    }

    fn cut(&mut self, of: &DayOf, until: u64) {
        while let Some((first, _)) = self.rows.first_key_value() {
            let ends = first - (first - of.open) % MINUTE + MINUTE;
            if ends > until {
                return;
            }
            let later = self.rows.split_off(&ends);
            let held = std::mem::replace(&mut self.rows, later);
            let rows: Vec<Row> = held.into_values().map(|(_, row)| row).collect();
            self.made
                .extend(Minute::recorded(of, ends, &rows, self.before.as_ref()));
            self.before = rows.into_iter().next_back();
            self.cut_until = ends;
        }
    }

    fn cut_what_is_over(&mut self, of: &DayOf, now: u64) {
        let newest = self.rows.last_key_value().map_or(0, |(second, _)| *second);
        self.cut(of, newest.max(now.saturating_sub(STOPPED_AFTER)));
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
}

impl Recorder {
    pub fn of(root: PathBuf, asked: Asked) -> Self {
        Self {
            root,
            asked,
            tails: Vec::new(),
            of: None,
            cutting: Cutting::default(),
        }
    }

    pub fn day(&self) -> Option<&DayOf> {
        self.of.as_ref()
    }

    pub fn refused_frames(&self) -> u64 {
        self.tails.iter().map(Tail::refused_frames).sum()
    }

    pub fn late_rows(&self) -> u64 {
        self.cutting.late_rows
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
        for tail in &mut self.tails {
            let segment = tail.file().segment;
            let (of, cutting) = (&mut self.of, &mut self.cutting);
            let mut other = None;
            tail.read_on(&mut |entry, payload, header| {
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
                let order = (entry.timestamp_ms, segment, entry.offset);
                let frame = ChainFrame::validated(payload, header, entry.width);
                cutting.take(day, order, &frame);
            })?;
            other.map_or(Ok(()), Err)?;
        }
        Ok(())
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
            self.cutting.cut_what_is_over(of, now);
        }
        Ok(std::mem::take(&mut self.cutting.made))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/recorder.rs"]
mod tests;

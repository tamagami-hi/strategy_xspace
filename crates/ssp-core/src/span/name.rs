use std::fmt;
use time::macros::format_description;
use time::{Date, PrimitiveDateTime};

const PREFIX: &str = "nsccl";
const SUFFIX: &str = "spn.zst";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    BeginOfDay,
    Intraday2,
    Intraday3,
    Intraday4,
    Intraday5,
    EndOfDay,
}

impl Kind {
    pub const DAY: [Self; 5] = [
        Self::BeginOfDay,
        Self::Intraday2,
        Self::Intraday3,
        Self::Intraday4,
        Self::Intraday5,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::BeginOfDay => "i1",
            Self::Intraday2 => "i2",
            Self::Intraday3 => "i3",
            Self::Intraday4 => "i4",
            Self::Intraday5 => "i5",
            Self::EndOfDay => "s",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::DAY
            .into_iter()
            .chain([Self::EndOfDay])
            .find(|kind| kind.name() == name)
    }

    pub fn is_settlement(self) -> bool {
        self == Self::EndOfDay
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpanName {
    pub date: Date,
    pub kind: Kind,
}

impl SpanName {
    pub fn parse(file: &str) -> Option<Self> {
        let mut parts = file.splitn(4, '.');
        if parts.next()? != PREFIX {
            return None;
        }
        let date = compact_date(parts.next()?)?;
        let kind = Kind::from_name(parts.next()?)?;
        (parts.next()? == SUFFIX).then_some(Self { date, kind })
    }

    pub fn stem(&self) -> String {
        let (year, month, day) = self.date.to_calendar_date();
        let month = u8::from(month);
        let kind = self.kind.name();
        format!("{PREFIX}.{year:04}{month:02}{day:02}.{kind}")
    }
}

impl fmt::Display for SpanName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{SUFFIX}", self.stem())
    }
}

pub(super) fn compact_date(text: &str) -> Option<Date> {
    Date::parse(text, &format_description!("[year][month][day]")).ok()
}

pub(super) fn compact_moment(text: &str) -> Option<PrimitiveDateTime> {
    let format = format_description!("[year][month][day][hour][minute]");
    PrimitiveDateTime::parse(text, &format).ok()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/span/name.rs"]
mod tests;

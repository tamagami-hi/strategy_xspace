use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use time::{Date, Month};

pub const INDICES: &str = "INDICES";
pub const NAME_BYTES: usize = 31;
const DAY_FILE_SUFFIX: &str = ".bin.zst";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Underlying {
    bytes: [u8; NAME_BYTES],
    length: u8,
}

impl Underlying {
    pub fn from_name(name: &str) -> Option<Self> {
        let given = name.as_bytes();
        let well_formed = (1..=NAME_BYTES).contains(&given.len())
            && given
                .iter()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
        if !well_formed {
            return None;
        }
        let mut bytes = [0; NAME_BYTES];
        bytes[..given.len()].copy_from_slice(given);
        Some(Self {
            bytes,
            length: given.len() as u8,
        })
    }

    pub fn name(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.length)])
            .expect("an underlying's name is capital letters and digits")
    }
}

impl fmt::Debug for Underlying {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Underlying")
            .field(&self.name())
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatrixKind {
    Stocks,
    IndexFno,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayFileName {
    pub date: Date,
    pub segment: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentFile {
    pub path: PathBuf,
    pub relative: String,
    pub segment: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainDayFiles {
    pub underlying: Underlying,
    pub date: Date,
    pub segments: Vec<SegmentFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IgnoredReason {
    Dotfile,
    NotADayFile,
    UnknownUnderlying,
}

impl IgnoredReason {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dotfile => "dotfile",
            Self::NotADayFile => "not_a_day_file",
            Self::UnknownUnderlying => "unknown_underlying",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ignored {
    pub relative: String,
    pub reason: IgnoredReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChainListing {
    pub days: Vec<ChainDayFiles>,
    pub ignored: Vec<Ignored>,
}

pub fn parse_date(text: &str) -> Option<Date> {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<u16> {
        bytes[from..to].iter().try_fold(0u16, |value, byte| {
            byte.is_ascii_digit()
                .then(|| value * 10 + u16::from(byte - b'0'))
        })
    };
    let month = Month::try_from(u8::try_from(number(5, 7)?).ok()?).ok()?;
    let day = u8::try_from(number(8, 10)?).ok()?;
    Date::from_calendar_date(i32::from(number(0, 4)?), month, day).ok()
}

pub fn parse_day_file_name(name: &str) -> Option<DayFileName> {
    let stem = name.strip_suffix(DAY_FILE_SUFFIX)?;
    let (day, segment) = match stem.split_once('.') {
        None => (stem, 1),
        Some((day, part)) => (day, parse_segment(part)?),
    };
    Some(DayFileName {
        date: parse_date(day)?,
        segment,
    })
}

fn parse_segment(part: &str) -> Option<u32> {
    let digits = part.strip_prefix('p')?;
    let well_formed = !digits.is_empty()
        && !digits.starts_with('0')
        && digits.bytes().all(|byte| byte.is_ascii_digit());
    let number: u32 = digits.parse().ok().filter(|_| well_formed)?;
    (number >= 2).then_some(number)
}

pub fn list_chain_days(root: &Path, only: Option<Underlying>) -> io::Result<ChainListing> {
    let mut listing = ChainListing::default();
    match only {
        Some(underlying) => list_underlying(root, underlying, &mut listing)?,
        None => {
            for (name, path) in entries(&root.join(INDICES))? {
                let relative = format!("{INDICES}/{name}");
                let underlying = Underlying::from_name(&name).filter(|_| path.is_dir());
                let reason = if name.starts_with('.') {
                    IgnoredReason::Dotfile
                } else if let Some(underlying) = underlying {
                    list_underlying(root, underlying, &mut listing)?;
                    continue;
                } else if path.is_dir() {
                    IgnoredReason::UnknownUnderlying
                } else {
                    IgnoredReason::NotADayFile
                };
                listing.ignored.push(Ignored { relative, reason });
            }
        }
    }
    listing.days.sort_by_key(|day| (day.underlying, day.date));
    listing.ignored.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(listing)
}

pub fn chain_day_files(
    root: &Path,
    underlying: Underlying,
    date: Date,
) -> io::Result<Option<ChainDayFiles>> {
    if !root.join(INDICES).join(underlying.name()).is_dir() {
        return Ok(None);
    }
    let mut listing = ChainListing::default();
    list_underlying(root, underlying, &mut listing)?;
    Ok(listing.days.into_iter().find(|day| day.date == date))
}

fn list_underlying(
    root: &Path,
    underlying: Underlying,
    listing: &mut ChainListing,
) -> io::Result<()> {
    let folder = format!("{INDICES}/{}", underlying.name());
    let mut days: BTreeMap<Date, Vec<SegmentFile>> = BTreeMap::new();
    for (name, path) in entries(&root.join(&folder))? {
        let relative = format!("{folder}/{name}");
        let parsed = parse_day_file_name(&name).filter(|_| !path.is_dir());
        match parsed {
            _ if name.starts_with('.') => listing.ignored.push(Ignored {
                relative,
                reason: IgnoredReason::Dotfile,
            }),
            Some(parsed) => days.entry(parsed.date).or_default().push(SegmentFile {
                path,
                relative,
                segment: parsed.segment,
            }),
            None => listing.ignored.push(Ignored {
                relative,
                reason: IgnoredReason::NotADayFile,
            }),
        }
    }
    for (date, mut segments) in days {
        segments.sort_by_key(|segment| segment.segment);
        listing.days.push(ChainDayFiles {
            underlying,
            date,
            segments,
        });
    }
    Ok(())
}

fn entries(folder: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        found.push((
            entry.file_name().to_string_lossy().into_owned(),
            entry.path(),
        ));
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/layout.rs"]
mod tests;

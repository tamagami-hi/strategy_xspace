use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use time::{Date, Month};

pub const INDICES: &str = "INDICES";
pub const INDICES_FNO: &str = "INDICES_FnO";
pub const STOCKS: &str = "STOCKS";
pub const NAME_BYTES: usize = 31;
const DAY_FILE_SUFFIX: &str = ".bin.zst";
const RUNNING_FILE_SUFFIX: &str = ".bin";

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
        well_formed.then(|| Self::of_bytes(given))
    }

    pub fn of_tradingsymbol(symbol: &str) -> Option<Self> {
        let given = symbol.as_bytes();
        let well_formed = (1..=NAME_BYTES).contains(&given.len())
            && !given.iter().any(|byte| matches!(byte, b':' | 0));
        well_formed.then(|| Self::of_bytes(given))
    }

    fn of_bytes(given: &[u8]) -> Self {
        let mut bytes = [0; NAME_BYTES];
        bytes[..given.len()].copy_from_slice(given);
        Self {
            bytes,
            length: given.len() as u8,
        }
    }

    pub fn name(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.length)])
            .expect("an underlying's name is UTF-8")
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

impl MatrixKind {
    pub const ALL: [Self; 2] = [Self::IndexFno, Self::Stocks];

    pub fn folder(self) -> &'static str {
        match self {
            Self::Stocks => STOCKS,
            Self::IndexFno => INDICES_FNO,
        }
    }

    pub fn from_folder(folder: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.folder() == folder)
    }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixDayFiles {
    pub kind: MatrixKind,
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatrixListing {
    pub days: Vec<MatrixDayFiles>,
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
    parse_name(name, DAY_FILE_SUFFIX)
}

fn parse_name(name: &str, suffix: &str) -> Option<DayFileName> {
    let stem = name.strip_suffix(suffix)?;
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

pub fn matrix_day_files(
    root: &Path,
    kind: MatrixKind,
    date: Date,
) -> io::Result<Option<MatrixDayFiles>> {
    if !root.join(kind.folder()).is_dir() {
        return Ok(None);
    }
    let listing = list_matrix_days(root, kind)?;
    Ok(listing.days.into_iter().find(|day| day.date == date))
}

pub fn list_matrix_days(root: &Path, kind: MatrixKind) -> io::Result<MatrixListing> {
    let mut listing = MatrixListing::default();
    for (date, segments) in day_files(root, kind.folder(), &mut listing.ignored)? {
        listing.days.push(MatrixDayFiles {
            kind,
            date,
            segments,
        });
    }
    Ok(listing)
}

pub fn running_files(
    root: &Path,
    underlying: Underlying,
    date: Date,
) -> io::Result<Vec<SegmentFile>> {
    let folder = format!("{INDICES}/{}", underlying.name());
    let named = entries(&root.join(&folder))?.into_iter();
    let mut files: Vec<_> = named
        .filter_map(|(name, path)| {
            let parsed = parse_name(&name, RUNNING_FILE_SUFFIX)?;
            (parsed.date == date).then(|| SegmentFile {
                path,
                relative: format!("{folder}/{name}"),
                segment: parsed.segment,
            })
        })
        .collect();
    files.sort_by_key(|file| file.segment);
    Ok(files)
}

fn list_underlying(
    root: &Path,
    underlying: Underlying,
    listing: &mut ChainListing,
) -> io::Result<()> {
    let folder = format!("{INDICES}/{}", underlying.name());
    for (date, segments) in day_files(root, &folder, &mut listing.ignored)? {
        listing.days.push(ChainDayFiles {
            underlying,
            date,
            segments,
        });
    }
    Ok(())
}

fn day_files(
    root: &Path,
    folder: &str,
    ignored: &mut Vec<Ignored>,
) -> io::Result<BTreeMap<Date, Vec<SegmentFile>>> {
    let mut days: BTreeMap<Date, Vec<SegmentFile>> = BTreeMap::new();
    for (name, path) in entries(&root.join(folder))? {
        let relative = format!("{folder}/{name}");
        let parsed = parse_day_file_name(&name).filter(|_| !path.is_dir());
        match parsed {
            _ if name.starts_with('.') => ignored.push(Ignored {
                relative,
                reason: IgnoredReason::Dotfile,
            }),
            Some(parsed) => days.entry(parsed.date).or_default().push(SegmentFile {
                path,
                relative,
                segment: parsed.segment,
            }),
            None => ignored.push(Ignored {
                relative,
                reason: IgnoredReason::NotADayFile,
            }),
        }
    }
    for segments in days.values_mut() {
        segments.sort_by_key(|segment| segment.segment);
    }
    Ok(days)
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

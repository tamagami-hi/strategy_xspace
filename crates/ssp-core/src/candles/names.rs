use crate::archive::layout::parse_date;
use crate::exchange::Exchange;
use crate::spec::series::BarTimeframe;
use crate::view::bars::Timeframe as DerivedTimeframe;
use std::path::{Component, Path, PathBuf};
use time::Date;

pub const DAY_FILE_SUFFIX: &str = ".bin.zst";
pub const PARTIAL_SUFFIX: &str = ".partial";
const MINUTE_STEPS: [u32; 9] = [1, 3, 5, 10, 15, 30, 60, 120, 240];
const SECONDS_PER_MINUTE: u64 = 60;
const MILLIS: u64 = 1000;

pub fn folder_name(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '.' | '_' | '-' => c,
            _ => '_',
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Segment {
    Index,
    Chain,
    Futures,
    Equity,
    Fno,
}

impl Segment {
    pub const ALL: [Self; 5] = [
        Self::Index,
        Self::Chain,
        Self::Futures,
        Self::Equity,
        Self::Fno,
    ];

    pub fn folder(self) -> &'static str {
        match self {
            Self::Index => "INDEX",
            Self::Chain => "CHAIN",
            Self::Futures => "FUTURES",
            Self::Equity => "EQUITY",
            Self::Fno => "FNO",
        }
    }

    pub fn from_folder(folder: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|segment| segment.folder() == folder)
    }

    pub fn has_group(self) -> bool {
        self != Self::Equity
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timeframe {
    minutes: u32,
}

impl Timeframe {
    pub const MINUTE: Self = Self { minutes: 1 };

    pub fn every() -> impl Iterator<Item = Self> {
        MINUTE_STEPS.into_iter().map(|minutes| Self { minutes })
    }

    pub fn of_minutes(minutes: u32) -> Option<Self> {
        MINUTE_STEPS.contains(&minutes).then_some(Self { minutes })
    }

    pub fn of_bar(bar: BarTimeframe) -> Option<Self> {
        match bar.derived() {
            DerivedTimeframe::Minutes(minutes) => Self::of_minutes(u32::from(minutes.get())),
            DerivedTimeframe::Session => None,
        }
    }

    pub fn minutes(self) -> u32 {
        self.minutes
    }

    pub fn from_folder(folder: &str) -> Option<Self> {
        let minutes: u32 = folder.strip_suffix("MIN")?.parse().ok()?;
        let named = folder == format!("{minutes}MIN");
        (named && MINUTE_STEPS.contains(&minutes)).then_some(Self { minutes })
    }

    pub fn folder(self) -> String {
        format!("{}MIN", self.minutes)
    }

    pub fn step_seconds(self) -> u64 {
        u64::from(self.minutes) * SECONDS_PER_MINUTE
    }

    pub fn close_second(self, start_ms: u64) -> u64 {
        start_ms / MILLIS + self.step_seconds()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Skip {
    Partial,
    WrongYear,
    Misnamed,
}

impl Skip {
    pub fn name(self) -> &'static str {
        match self {
            Self::Partial => "partial",
            Self::WrongYear => "wrong_year",
            Self::Misnamed => "misnamed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub timeframe: Timeframe,
    pub segment: Segment,
    pub exchange: Exchange,
    pub folder: Option<String>,
    pub date: Date,
}

impl Place {
    pub fn relative(&self) -> PathBuf {
        let mut path = PathBuf::from(self.timeframe.folder());
        path.push(self.segment.folder());
        path.push(self.exchange.name());
        if let Some(folder) = &self.folder {
            path.push(folder);
        }
        path.push(self.date.year().to_string());
        path.push(format!("{}{DAY_FILE_SUFFIX}", self.date));
        path
    }

    pub fn of_relative(relative: &Path) -> Result<Self, Skip> {
        let parts: Vec<&str> = relative
            .components()
            .map(|part| match part {
                Component::Normal(name) => name.to_str(),
                _ => None,
            })
            .collect::<Option<_>>()
            .ok_or(Skip::Misnamed)?;
        let (file, folders) = parts.split_last().ok_or(Skip::Misnamed)?;
        if file.ends_with(PARTIAL_SUFFIX) {
            return Err(Skip::Partial);
        }
        let (year, folders) = folders.split_last().ok_or(Skip::Misnamed)?;
        let date = day_of(year, file)?;
        let [timeframe, segment, exchange, group @ ..] = folders else {
            return Err(Skip::Misnamed);
        };
        let timeframe = Timeframe::from_folder(timeframe).ok_or(Skip::Misnamed)?;
        let segment = Segment::from_folder(segment).ok_or(Skip::Misnamed)?;
        let exchange = Exchange::from_name(exchange).ok_or(Skip::Misnamed)?;
        let folder = match (segment.has_group(), group) {
            (true, [folder]) if safe(folder) => Some((*folder).to_string()),
            (false, []) => None,
            _ => return Err(Skip::Misnamed),
        };
        Ok(Self {
            timeframe,
            segment,
            exchange,
            folder,
            date,
        })
    }
}

pub fn day_of(year: &str, file: &str) -> Result<Date, Skip> {
    if file.ends_with(PARTIAL_SUFFIX) {
        return Err(Skip::Partial);
    }
    let date = file
        .strip_suffix(DAY_FILE_SUFFIX)
        .and_then(parse_date)
        .ok_or(Skip::Misnamed)?;
    let year: i32 = match year.len() {
        4 => year.parse().map_err(|_| Skip::Misnamed)?,
        _ => return Err(Skip::Misnamed),
    };
    if year != date.year() {
        return Err(Skip::WrongYear);
    }
    Ok(date)
}

fn safe(folder: &str) -> bool {
    !folder.is_empty() && folder_name(folder) == folder && folder.chars().any(|c| c != '.')
}

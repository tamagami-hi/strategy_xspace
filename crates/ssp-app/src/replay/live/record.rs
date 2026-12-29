use crate::replay::grid::MILLIS;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ssp_core::archive::layout::{Underlying, parse_date};
use ssp_core::live::apart::Apart;
use ssp_core::live::day::RunningDay;
use ssp_core::whatif::spot::{Hours, MINUTE};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use time::Date;

const VERSION: u32 = 1;
const PARTIAL: &str = "partial";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compared {
    pub minutes_compared: usize,
    pub minutes_differ: usize,
    pub prices: Option<Apart>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    version: u32,
    underlying: String,
    date: String,
    expiry: String,
    open: u64,
    first: u64,
    last: u64,
    checksums: Vec<Option<u32>>,
    archive: Option<Compared>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub underlying: Underlying,
    pub date: Date,
    pub expiry: Date,
    pub first: u64,
    pub last: u64,
    pub archive: Option<Compared>,
    open: u64,
    checksums: Vec<Option<u32>>,
}

fn ends(open: u64) -> impl Iterator<Item = u64> + Clone {
    (1..).map(move |minute: u64| open + minute * MINUTE)
}

impl Record {
    pub fn of(day: &RunningDay, hours: Hours, (first, last): (u64, u64)) -> Self {
        let checked = |ends| day.minute(ends).map(|minute| minute.checksum());
        let minutes = ends(hours.open).take_while(|ends| *ends <= last);
        Self {
            underlying: day.of().underlying,
            date: day.of().date,
            expiry: day.of().expiry,
            open: hours.open,
            first,
            last,
            checksums: minutes.map(checked).collect(),
            archive: None,
        }
    }

    pub fn hours(&self) -> Hours {
        Hours {
            open: self.open,
            close: self.last,
        }
    }

    pub fn compared_with(&self, archived: &RunningDay, used_day: Option<&RunningDay>) -> Compared {
        let used = ends(self.open).zip(&self.checksums);
        let used = used.filter_map(|(ends, sum)| Some((ends, (*sum)?)));
        let differs = |(ends, sum): &(u64, u32)| {
            let archived = archived.minute(*ends).map(|minute| minute.checksum());
            archived != Some(*sum)
        };
        let minutes_differ = used.clone().filter(differs).count();
        let prices_of = |day: &RunningDay| {
            let mut prices = None;
            for (ends, sum) in used.clone() {
                let held = day.minute(ends).filter(|minute| minute.checksum() == sum);
                if let (Some(held), Some(archived)) = (held, archived.minute(ends)) {
                    prices
                        .get_or_insert_with(Apart::default)
                        .add(held, archived);
                }
            }
            prices
        };
        let the_same = || (minutes_differ == 0).then(|| prices_of(archived)).flatten();
        Compared {
            minutes_compared: used.clone().count(),
            minutes_differ,
            prices: used_day.and_then(&prices_of).or_else(the_same),
        }
    }

    pub fn view(&self) -> Value {
        json!({
            "underlying": self.underlying.name(),
            "date": self.date.to_string(),
            "minute_ts": self.last * MILLIS,
            "archive": self.archive,
        })
    }

    pub fn write(&self, folder: &Path) -> io::Result<()> {
        let kept = Kept {
            version: VERSION,
            underlying: self.underlying.name().to_string(),
            date: self.date.to_string(),
            expiry: self.expiry.to_string(),
            open: self.open,
            first: self.first,
            last: self.last,
            checksums: self.checksums.clone(),
            archive: self.archive,
        };
        fs::create_dir_all(folder)?;
        let file = folder.join(format!("{}.json", kept.underlying));
        let partial = file.with_extension(PARTIAL);
        fs::write(&partial, serde_json::to_vec(&kept)?)?;
        fs::rename(&partial, file)
    }

    fn read(file: &Path) -> Result<Self, String> {
        let bytes = fs::read(file).map_err(|error| error.to_string())?;
        let kept: Kept = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        if kept.version != VERSION {
            return Err(format!("its version is {}", kept.version));
        }
        let date = |text: &str| parse_date(text).ok_or_else(|| format!("{text:?} is no date"));
        let underlying = Underlying::from_name(&kept.underlying);
        Ok(Self {
            underlying: underlying.ok_or_else(|| format!("{:?} is unknown", kept.underlying))?,
            date: date(&kept.date)?,
            expiry: date(&kept.expiry)?,
            open: kept.open,
            first: kept.first,
            last: kept.last,
            checksums: kept.checksums,
            archive: kept.archive,
        })
    }

    pub fn read_all(folder: &Path) -> Vec<Self> {
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Vec::new(),
            Err(error) => {
                tracing::warn!("the last live pictures: {}: {error}", folder.display());
                return Vec::new();
            }
        };
        let files = entries.filter_map(|entry| entry.ok().map(|entry| entry.path()));
        let files = files.filter(|file| file.extension().is_some_and(|end| end == "json"));
        let read = files.filter_map(|file| {
            let read = Self::read(&file);
            read.inspect_err(|why| tracing::warn!("{} is passed over: {why}", file.display()))
                .ok()
        });
        read.collect()
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/live_record.rs"]
mod tests;

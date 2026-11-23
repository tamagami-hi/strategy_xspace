use super::compact::VERSION;
use super::elm::stored::{ElmFile, contract_file, stock_file};
use super::name::{Kind, SpanName};
use super::refusal::{Refusal, Refused, bad_value, unread};
use super::stored::Stored;
use crate::archive::layout::parse_date;
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::results::settings::iso_date;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use time::macros::format_description;
use time::{Date, PrimitiveDateTime};

pub const TABLES_FOLDER: &str = "market/span";
const NSE_CLEARING: &str = "nse";
const MANIFEST: &str = "manifest.json";
const PARTIAL: &str = ".partial";
const SECONDS_OF_A_MINUTE: u64 = 60;

#[derive(Deserialize)]
struct Manifest {
    #[serde(with = "iso_date")]
    date: Date,
    files: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    file: String,
    sha256: String,
    #[serde(rename = "zippedAt")]
    zipped_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub stored: Stored,
    zipped: PrimitiveDateTime,
}

impl Published {
    pub fn kind(&self) -> Kind {
        self.stored.name.kind
    }

    pub fn zipped(&self) -> PrimitiveDateTime {
        self.zipped
    }

    pub fn earliest(&self) -> u64 {
        after(self.zipped)
    }

    pub fn in_force(&self, created: PrimitiveDateTime) -> u64 {
        after(self.zipped.max(created))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanDay {
    pub date: Date,
    pub partial: bool,
    pub spans: Vec<Published>,
    pub contract_elm: Option<ElmFile>,
    pub stock_elm: Option<ElmFile>,
}

#[derive(Debug, Clone)]
pub struct SpanFolder {
    published: PathBuf,
    tables: PathBuf,
}

fn after(minute: PrimitiveDateTime) -> u64 {
    unix_second(minute.date(), minute.time()) + SECONDS_OF_A_MINUTE
}

fn clearing(exchange: Exchange) -> Option<&'static str> {
    match exchange {
        Exchange::Nse => Some(NSE_CLEARING),
        Exchange::Bse => None,
    }
}

fn manifest_of(folder: &Path) -> Result<Manifest, Refusal> {
    let bytes = fs::read(folder.join(MANIFEST)).map_err(|error| unread(&error))?;
    serde_json::from_slice(&bytes).map_err(|error| Refusal::Malformed(error.to_string()))
}

fn is_folder(path: &Path) -> io::Result<bool> {
    match fs::metadata(path) {
        Ok(found) => Ok(found.is_dir()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn zip_time(entry: &Entry) -> Result<PrimitiveDateTime, Refusal> {
    let text = entry
        .zipped_at
        .as_deref()
        .ok_or_else(|| Refusal::Incomplete(entry.file.clone(), "zip time in its manifest"))?;
    let format = format_description!("[year]-[month]-[day]T[hour]:[minute]");
    let wanted = "a moment written YYYY-MM-DDThh:mm";
    PrimitiveDateTime::parse(text, &format)
        .map_err(|_| bad_value("the zip time", &entry.file, text, wanted))
}

impl SpanFolder {
    pub fn new(published: PathBuf, tables: PathBuf) -> Self {
        Self { published, tables }
    }

    pub fn holds(&self, exchange: Exchange, date: Date) -> bool {
        !matches!(self.folder(exchange, date), Ok(None))
    }

    pub fn dates(&self, exchange: Exchange) -> io::Result<Vec<Date>> {
        let Some(clearing) = clearing(exchange) else {
            return Ok(Vec::new());
        };
        let mut dates = BTreeSet::new();
        for entry in fs::read_dir(self.published.join(clearing))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let date = parse_date(name.strip_suffix(PARTIAL).unwrap_or(&name));
            let holds = is_folder(&entry.path()).unwrap_or(true);
            dates.extend(date.filter(|_| holds));
        }
        Ok(dates.into_iter().collect())
    }

    pub fn day(&self, exchange: Exchange, date: Date) -> Result<Option<SpanDay>, Refused> {
        let Some(folder) = self.folder(exchange, date)? else {
            return Ok(None);
        };
        self.read(&folder, date).map(Some).map_err(|refusal| {
            let file = format!("{date}/{MANIFEST}");
            Refused { file, refusal }
        })
    }

    fn folder(&self, exchange: Exchange, date: Date) -> Result<Option<PathBuf>, Refused> {
        let Some(clearing) = clearing(exchange) else {
            return Ok(None);
        };
        let clearing = self.published.join(clearing);
        for name in [date.to_string(), format!("{date}{PARTIAL}")] {
            let folder = clearing.join(&name);
            match is_folder(&folder) {
                Ok(true) => return Ok(Some(folder)),
                Ok(false) => {}
                Err(error) => {
                    let refusal = unread(&error);
                    return Err(Refused {
                        file: name,
                        refusal,
                    });
                }
            }
        }
        Ok(None)
    }

    fn read(&self, folder: &Path, date: Date) -> Result<SpanDay, Refusal> {
        let manifest = manifest_of(folder)?;
        if manifest.date != date {
            let (found, named) = (manifest.date, date);
            return Err(Refusal::Date { found, named });
        }
        let mut day = SpanDay {
            date,
            partial: folder.ends_with(format!("{date}{PARTIAL}")),
            spans: Vec::new(),
            contract_elm: None,
            stock_elm: None,
        };
        for entry in manifest.files {
            let path = folder.join(&entry.file);
            if let Some(name) = SpanName::parse(&entry.file) {
                day.spans.push(self.published(name, date, path, &entry)?);
                continue;
            }
            let sha256 = entry.sha256;
            if entry.file == contract_file(date) {
                day.contract_elm = Some(ElmFile { path, sha256 });
            } else if entry.file == stock_file(date) {
                day.stock_elm = Some(ElmFile { path, sha256 });
            }
        }
        day.spans.sort_by_key(Published::kind);
        Ok(day)
    }

    fn published(
        &self,
        name: SpanName,
        date: Date,
        source: PathBuf,
        entry: &Entry,
    ) -> Result<Published, Refusal> {
        if name.date != date {
            let (found, named) = (name.date, date);
            return Err(Refusal::Date { found, named });
        }
        let table = self
            .tables
            .join(NSE_CLEARING)
            .join(date.to_string())
            .join(format!("{}.{VERSION}.span", name.stem()));
        Ok(Published {
            zipped: zip_time(entry)?,
            stored: Stored {
                name,
                source,
                sha256: entry.sha256.clone(),
                table,
            },
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/span/folder.rs"]
mod tests;

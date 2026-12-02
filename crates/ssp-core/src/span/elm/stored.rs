use super::super::refusal::{Refusal, Refused};
use super::super::stored::verified;
use super::ElmDay;
use flate2::read::MultiGzDecoder;
use std::collections::BTreeSet;
use std::path::PathBuf;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElmFile {
    pub path: PathBuf,
    pub sha256: String,
}

impl ElmFile {
    pub fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    fn bytes(&self) -> Result<Vec<u8>, Refused> {
        verified(&self.path, &self.sha256).map_err(|refusal| self.refused(refusal))
    }

    fn refused(&self, refusal: Refusal) -> Refused {
        Refused {
            file: self.name(),
            refusal,
        }
    }
}

pub fn indian(date: Date) -> String {
    let (year, month, day) = date.to_calendar_date();
    format!("{day:02}{:02}{year:04}", u8::from(month))
}

pub fn contract_file(date: Date) -> String {
    format!("F_AEL_OPT_CONTRACTS_{}.csv.gz", indian(date))
}

pub fn stock_file(date: Date) -> String {
    format!("ael_{}.csv", indian(date))
}

pub fn open(
    date: Date,
    wanted: &BTreeSet<String>,
    contracts: Option<&ElmFile>,
    stocks: Option<&ElmFile>,
) -> Result<ElmDay, Refused> {
    let mut day = ElmDay::default();
    if let Some(file) = stocks {
        let bytes = file.bytes()?;
        day.read_stocks(bytes.as_slice(), date, wanted)
            .map_err(|refusal| file.refused(refusal))?;
    }
    if let Some(file) = contracts {
        let bytes = file.bytes()?;
        day.read_contracts(MultiGzDecoder::new(bytes.as_slice()), wanted)
            .map_err(|refusal| file.refused(refusal))?;
    }
    Ok(day)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/span/elm/stored.rs"]
mod tests;

use super::candle_files::CandleFiles;
use crate::candles::names::{Place, Segment, Timeframe, day_of, folder_name};
use crate::candles::read::candle_header;
use crate::exchange::Exchange;
use crate::instrument::{Exchange as KeyExchange, InstrumentKey, Kind, OptionSide};
use std::fs;
use std::path::{Path, PathBuf};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexRow {
    pub name: String,
    pub exchange: Exchange,
    pub key: Option<InstrumentKey>,
    pub first_date: Date,
    pub last_date: Date,
}

impl CandleFiles {
    pub fn indices(&self) -> Vec<IndexRow> {
        let mut rows = Vec::new();
        for (exchange, venue) in names(&self.index_root()) {
            let Some(exchange) = Exchange::from_name(&exchange) else {
                continue;
            };
            for (folder, _) in names(&venue) {
                let dates = self.index_dates(exchange, &folder);
                let (Some(first), Some(last)) = (dates.first(), dates.last()) else {
                    continue;
                };
                let Some(name) = self.newest_name(exchange, &folder, &dates) else {
                    continue;
                };
                let key = InstrumentKey::new(
                    Kind::Idx,
                    KeyExchange::cash(exchange),
                    &name,
                    None,
                    0,
                    OptionSide::None,
                )
                .ok();
                rows.push(IndexRow {
                    name,
                    exchange,
                    key,
                    first_date: *first,
                    last_date: *last,
                });
            }
        }
        rows.sort_by(|left, right| {
            (left.exchange.name(), &left.name).cmp(&(right.exchange.name(), &right.name))
        });
        rows
    }

    pub fn index_dates(&self, exchange: Exchange, folder: &str) -> Vec<Date> {
        let group = self
            .index_root()
            .join(exchange.name())
            .join(folder_name(folder));
        let mut dates: Vec<Date> = names(&group)
            .into_iter()
            .flat_map(|(year, path)| {
                names(&path)
                    .into_iter()
                    .filter_map(move |(file, _)| day_of(&year, &file).ok())
            })
            .collect();
        dates.sort_unstable();
        dates.dedup();
        dates
    }

    fn newest_name(&self, exchange: Exchange, folder: &str, dates: &[Date]) -> Option<String> {
        dates.iter().rev().find_map(|date| {
            let place = Place {
                timeframe: Timeframe::MINUTE,
                segment: Segment::Index,
                exchange,
                folder: Some(folder.to_string()),
                date: *date,
            };
            candle_header(&self.root, &place)
                .ok()
                .map(|header| header.name)
        })
    }

    fn index_root(&self) -> PathBuf {
        self.root
            .join(Timeframe::MINUTE.folder())
            .join(Segment::Index.folder())
    }
}

fn names(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        .collect();
    found.sort();
    found
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candle_indices.rs"]
mod tests;

use crate::candles::names::{Place, Segment, Skip, Timeframe, day_of, folder_name};
use crate::candles::read::chain_header;
use crate::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CandleDate {
    pub date: Date,
    pub spot: bool,
    pub chain: bool,
    pub vix: bool,
    pub futures: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Calendar {
    pub days: Vec<CandleDate>,
    pub skipped: BTreeMap<Skip, u64>,
    pub unreadable: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{name} has no exchange classified, so no candle folder is read")]
pub struct Unclassified {
    pub name: String,
}

struct Walk<'r> {
    root: &'r Path,
    skipped: BTreeMap<Skip, u64>,
    unreadable: Vec<PathBuf>,
}

pub fn index_days(root: &Path, name: &str) -> Result<Calendar, Unclassified> {
    index_days_at(root, name, Timeframe::MINUTE)
}

pub fn index_days_at(
    root: &Path,
    name: &str,
    timeframe: Timeframe,
) -> Result<Calendar, Unclassified> {
    let exchange = classified(UnderlyingKind::Index, name)?;
    let vix_exchange = classified(UnderlyingKind::Index, INDIA_VIX)?;
    let mut walk = Walk::new(root);
    let at = |segment, exchange, name| group_at(timeframe, segment, exchange, name);
    let chains = walk.dates(&at(Segment::Chain, exchange, Some(name)), true);
    let spots = walk.dates(&at(Segment::Index, exchange, Some(name)), true);
    let vixes = walk.dates(&at(Segment::Index, vix_exchange, Some(INDIA_VIX)), false);
    let futures = walk.dates(&at(Segment::Futures, exchange, Some(name)), false);
    let days = chains
        .union(&spots)
        .map(|date| CandleDate {
            date: *date,
            spot: spots.contains(date),
            chain: chains.contains(date),
            vix: vixes.contains(date),
            futures: futures.contains(date),
        })
        .collect();
    Ok(walk.into_calendar(days))
}

pub fn chain_days_at(
    root: &Path,
    name: &str,
    timeframe: Timeframe,
) -> Result<BTreeMap<Date, Timeframe>, Unclassified> {
    let mut read_from = BTreeMap::new();
    for day in index_days_at(root, name, timeframe)?.days.iter() {
        if day.chain {
            read_from.insert(day.date, timeframe);
        }
    }
    if timeframe != Timeframe::MINUTE {
        for day in index_days(root, name)?.days.iter().filter(|day| day.chain) {
            read_from.insert(day.date, Timeframe::MINUTE);
        }
    }
    Ok(read_from)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StockDerivativeDays {
    pub chain: BTreeSet<Date>,
    pub futures: BTreeSet<Date>,
}

pub fn stock_derivative_days(root: &Path, name: &str) -> Result<StockDerivativeDays, Unclassified> {
    let exchange = classified(UnderlyingKind::Stock, name)?;
    Ok(Walk::new(root).derivatives(exchange, name))
}

pub fn stock_days(root: &Path, name: &str) -> Result<Calendar, Unclassified> {
    let exchange = classified(UnderlyingKind::Stock, name)?;
    let mut walk = Walk::new(root);
    let equity = walk.dates(&group(Segment::Equity, exchange, None), true);
    let StockDerivativeDays {
        chain: chains,
        futures,
    } = walk.derivatives(exchange, name);
    let days = equity
        .iter()
        .chain(&chains)
        .chain(&futures)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|date| CandleDate {
            date: *date,
            spot: equity.contains(date),
            chain: chains.contains(date),
            vix: false,
            futures: futures.contains(date),
        })
        .collect();
    Ok(walk.into_calendar(days))
}

pub fn equity_days(root: &Path, exchange: Exchange) -> Calendar {
    let mut walk = Walk::new(root);
    let days = walk
        .dates(&group(Segment::Equity, exchange, None), true)
        .into_iter()
        .map(|date| CandleDate {
            date,
            spot: true,
            chain: false,
            vix: false,
            futures: false,
        })
        .collect();
    walk.into_calendar(days)
}

pub fn chain_expiries(
    root: &Path,
    kind: UnderlyingKind,
    name: &str,
    dates: &[Date],
) -> BTreeMap<Date, Date> {
    let Some(exchange) = exchange_of(kind, name) else {
        return BTreeMap::new();
    };
    let place = |date| Place {
        timeframe: Timeframe::MINUTE,
        segment: Segment::Chain,
        exchange,
        folder: Some(folder_name(name)),
        date,
    };
    dates
        .iter()
        .filter_map(|date| {
            let header = chain_header(root, &place(*date)).ok()?;
            Some((*date, header.expiry_date))
        })
        .collect()
}

pub fn chain_dates(days: &[CandleDate]) -> Vec<Date> {
    days.iter()
        .filter(|day| day.chain)
        .map(|day| day.date)
        .collect()
}

pub fn chain_underlyings(root: &Path) -> Vec<String> {
    let mut names = BTreeSet::new();
    for exchange in Exchange::ALL {
        let folder = root.join(group(Segment::Chain, exchange, None));
        let Ok(listing) = fs::read_dir(folder) else {
            continue;
        };
        for entry in listing.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder && exchange_of(UnderlyingKind::Index, &name) == Some(exchange) {
                names.insert(name);
            }
        }
    }
    names.into_iter().collect()
}

pub fn holds_chain(root: &Path, name: &str) -> bool {
    exchange_of(UnderlyingKind::Index, name).is_some_and(|exchange| {
        root.join(group(Segment::Chain, exchange, Some(name)))
            .is_dir()
    })
}

pub(crate) fn classified(kind: UnderlyingKind, name: &str) -> Result<Exchange, Unclassified> {
    exchange_of(kind, name).ok_or_else(|| Unclassified {
        name: name.to_string(),
    })
}

fn group(segment: Segment, exchange: Exchange, name: Option<&str>) -> PathBuf {
    group_at(Timeframe::MINUTE, segment, exchange, name)
}

fn group_at(
    timeframe: Timeframe,
    segment: Segment,
    exchange: Exchange,
    name: Option<&str>,
) -> PathBuf {
    let mut path = PathBuf::from(timeframe.folder());
    path.push(segment.folder());
    path.push(exchange.name());
    if let Some(name) = name {
        path.push(folder_name(name));
    }
    path
}

impl<'r> Walk<'r> {
    fn new(root: &'r Path) -> Self {
        Self {
            root,
            skipped: BTreeMap::new(),
            unreadable: Vec::new(),
        }
    }

    fn into_calendar(self, days: Vec<CandleDate>) -> Calendar {
        Calendar {
            days,
            skipped: self.skipped,
            unreadable: self.unreadable,
        }
    }

    fn derivatives(&mut self, exchange: Exchange, name: &str) -> StockDerivativeDays {
        let chain = self.dates(&group(Segment::Chain, exchange, Some(name)), true);
        let futures = Exchange::ALL
            .into_iter()
            .flat_map(|held| self.dates(&group(Segment::Futures, held, Some(name)), true))
            .collect();
        StockDerivativeDays { chain, futures }
    }

    fn dates(&mut self, group: &Path, counted: bool) -> BTreeSet<Date> {
        let mut dates = BTreeSet::new();
        let mut skips = Vec::new();
        for (year, is_folder) in self.entries(group) {
            if !is_folder {
                skips.push(Skip::Misnamed);
                continue;
            }
            for (file, is_folder) in self.entries(&group.join(&year)) {
                match (is_folder, day_of(&year, &file)) {
                    (false, Ok(date)) => {
                        dates.insert(date);
                    }
                    (false, Err(skip)) => skips.push(skip),
                    (true, _) => skips.push(Skip::Misnamed),
                }
            }
        }
        if counted {
            for skip in skips {
                *self.skipped.entry(skip).or_default() += 1;
            }
        }
        dates
    }

    fn entries(&mut self, folder: &Path) -> Vec<(String, bool)> {
        let listed = fs::read_dir(self.root.join(folder)).and_then(|listing| {
            listing
                .map(|entry| {
                    let entry = entry?;
                    let is_folder = entry.file_type()?.is_dir();
                    Ok((entry.file_name().to_string_lossy().into_owned(), is_folder))
                })
                .collect::<std::io::Result<Vec<_>>>()
        });
        match listed {
            Ok(found) => found,
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(_) => {
                self.unreadable.push(folder.to_path_buf());
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/calendar.rs"]
mod tests;

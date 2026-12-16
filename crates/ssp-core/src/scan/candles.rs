use crate::archive::layout::Underlying;
use crate::candles::equity::{equity_place, equity_stocks};
use crate::candles::names::{DAY_FILE_SUFFIX, Place, Segment, Skip, Timeframe, folder_name};
use crate::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use crate::instrument::{Exchange as KeyExchange, InstrumentKey, Kind, OptionSide};
use crate::scan::{Holding, ScanKind, ScanRecord, ScanState};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use time::Date;

pub const OHLC: &str = "OHLC";
pub const OTHER_EXCHANGE: &str = "the file's exchange is not the one the classifier gives";
pub const VIX_DERIVATIVE: &str = "India VIX has no option or future key";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CandleLeftOut {
    #[error("the classifier has no index row for {0}")]
    Unclassified(String),
    #[error(
        "{0} is not an index the classifier has a row for, nor a stock an EQUITY file of the \
         day lists"
    )]
    NoIndexChain(String),
    #[error("{0}")]
    NoKey(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOutSource {
    pub reason: String,
    pub days: u64,
    pub first: Date,
    pub last: Date,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandleListing {
    pub by_date: BTreeMap<Date, Vec<Place>>,
    pub skipped: BTreeMap<Skip, u64>,
    pub unreadable: Vec<PathBuf>,
}

impl CandleListing {
    pub fn listed(&self) -> u64 {
        self.by_date
            .values()
            .map(|places| places.len() as u64)
            .sum()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandleDecisions {
    pub left_out: BTreeMap<String, LeftOutSource>,
}

impl CandleDecisions {
    pub fn decide_date(&mut self, places: &[Place], stocks: &BTreeSet<String>) {
        for place in places {
            if let Err(reason) = decide(place, stocks) {
                self.leave_out(place, &reason);
            }
        }
    }

    fn leave_out(&mut self, place: &Place, reason: &CandleLeftOut) {
        let date = place.date;
        let left = self
            .left_out
            .entry(candle_source(place))
            .or_insert_with(|| LeftOutSource {
                reason: reason.to_string(),
                days: 0,
                first: date,
                last: date,
            });
        left.days += 1;
        left.first = left.first.min(date);
        left.last = left.last.max(date);
    }
}

pub fn scan_candle_root(
    root: &Path,
    mut seen: impl FnMut(ScanRecord),
) -> (CandleListing, CandleDecisions) {
    let listing = list_candle_sources(root);
    let mut decisions = CandleDecisions::default();
    for (date, places) in &listing.by_date {
        let stocks = match places.iter().any(is_equity_header) {
            true => {
                let record = equity_record(root, *date);
                let stocks = stocks_of(&record);
                seen(record);
                stocks
            }
            false => BTreeSet::new(),
        };
        decisions.decide_date(places, &stocks);
    }
    (listing, decisions)
}

pub fn candle_source(place: &Place) -> String {
    let mut parts = vec![
        OHLC.to_string(),
        place.timeframe.folder(),
        place.segment.folder().to_string(),
        place.exchange.name().to_string(),
    ];
    parts.extend(place.folder.clone());
    parts.join("/")
}

pub fn is_candle_source(source: &str) -> bool {
    source
        .strip_prefix(OHLC)
        .is_some_and(|rest| rest.starts_with('/'))
}

pub fn place_of(source: &str, date: Date) -> Option<Place> {
    let rest = source.strip_prefix(OHLC)?.strip_prefix('/')?;
    let file = format!("{date}{DAY_FILE_SUFFIX}");
    let relative = Path::new(rest).join(date.year().to_string()).join(file);
    let place = Place::of_relative(&relative).ok()?;
    (candle_source(&place) == source).then_some(place)
}

pub fn stock_exchange() -> Exchange {
    exchange_of(UnderlyingKind::Stock, "").expect("the classifier has one rule for every stock")
}

pub fn equity_source() -> String {
    candle_source(&equity_place(stock_exchange(), Date::MIN))
}

pub fn is_equity_header(place: &Place) -> bool {
    place.segment == Segment::Equity
        && place.timeframe == Timeframe::MINUTE
        && place.exchange == stock_exchange()
}

pub fn equity_record(root: &Path, date: Date) -> ScanRecord {
    let (source, kind) = (equity_source(), ScanKind::Candle);
    let refused = |reason: String| {
        ScanRecord::not_accepted(date, source.clone(), kind, ScanState::Refused, reason)
    };
    let exchange = stock_exchange();
    let stocks = match equity_stocks(root, exchange, date) {
        Ok(stocks) => stocks,
        Err(error) => return refused(error.to_string()),
    };
    let mut holdings = BTreeMap::new();
    for symbol in stocks {
        let none = OptionSide::None;
        let cash = KeyExchange::cash(exchange);
        match InstrumentKey::new(Kind::Eq, cash, &symbol, None, 0, none) {
            Ok(key) => {
                let holding = Holding {
                    key,
                    kite_token: None,
                    lot: None,
                };
                holdings.insert(key, holding);
            }
            Err(error) => {
                return refused(format!(
                    "the EQUITY file lists {symbol:?}, which no key can hold: {error}"
                ));
            }
        }
    }
    ScanRecord {
        holdings: Some(holdings.into_values().collect()),
        ..ScanRecord::unread(date, source, kind, ScanState::Accepted)
    }
}

pub fn stocks_of(record: &ScanRecord) -> BTreeSet<String> {
    let held = record.holdings.iter().flatten();
    held.map(|holding| holding.key.name().to_string()).collect()
}

pub fn decide(place: &Place, stocks: &BTreeSet<String>) -> Result<(), CandleLeftOut> {
    let folder = place.folder.clone().unwrap_or_default();
    let on_stocks_exchange = stock_exchange() == place.exchange;
    let listed = stocks.iter().any(|stock| folder_name(stock) == folder);
    let kept = match place.segment {
        Segment::Index if folder == INDIA_VIX => {
            let own = exchange_of(UnderlyingKind::Index, INDIA_VIX) == Some(place.exchange);
            own.then_some(())
                .ok_or(CandleLeftOut::NoKey(OTHER_EXCHANGE))?;
            true
        }
        Segment::Index => classified(&folder, place.exchange)?,
        Segment::Chain => classified(&folder, place.exchange)? || on_stocks_exchange && listed,
        Segment::Equity if !on_stocks_exchange => return Err(CandleLeftOut::NoKey(OTHER_EXCHANGE)),
        Segment::Equity => true,
        Segment::Futures => classified(&folder, place.exchange)? || listed,
        Segment::Fno => classified(&folder, place.exchange)? || on_stocks_exchange && listed,
    };
    match (kept, place.segment) {
        (true, _) => Ok(()),
        (false, Segment::Chain) => Err(CandleLeftOut::NoIndexChain(folder)),
        (false, _) => Err(CandleLeftOut::Unclassified(folder)),
    }
}

fn classified(folder: &str, exchange: Exchange) -> Result<bool, CandleLeftOut> {
    if folder == INDIA_VIX {
        return Err(CandleLeftOut::NoKey(VIX_DERIVATIVE));
    }
    let named = Underlying::from_name(folder).map(|underlying| underlying.name().to_string());
    match named.and_then(|name| exchange_of(UnderlyingKind::Index, &name)) {
        Some(found) if found != exchange => Err(CandleLeftOut::NoKey(OTHER_EXCHANGE)),
        found => Ok(found.is_some()),
    }
}

pub fn list_candle_sources(root: &Path) -> CandleListing {
    let mut lister = Lister {
        root,
        listing: CandleListing::default(),
    };
    let mut timeframes: Vec<(Timeframe, String)> = lister
        .entries(Path::new(""))
        .into_iter()
        .filter(|(_, is_folder)| *is_folder)
        .filter_map(|(name, _)| Timeframe::from_folder(&name).map(|found| (found, name)))
        .collect();
    timeframes.sort();
    for (_, timeframe) in timeframes {
        for segment in Segment::ALL {
            for exchange in Exchange::ALL {
                let base = Path::new(&timeframe)
                    .join(segment.folder())
                    .join(exchange.name());
                lister.list_segment(&base, segment.has_group());
            }
        }
    }
    let mut listing = lister.listing;
    for places in listing.by_date.values_mut() {
        places.sort();
    }
    listing
}

struct Lister<'r> {
    root: &'r Path,
    listing: CandleListing,
}

impl Lister<'_> {
    fn list_segment(&mut self, base: &Path, grouped: bool) {
        let groups = match grouped {
            false => vec![base.to_path_buf()],
            true => {
                let mut groups = Vec::new();
                for (name, is_folder) in self.entries(base) {
                    match is_folder {
                        true => groups.push(base.join(name)),
                        false => self.skip(Skip::Misnamed),
                    }
                }
                groups
            }
        };
        for group in groups {
            for (year, is_folder) in self.entries(&group) {
                if !is_folder {
                    self.skip(Skip::Misnamed);
                    continue;
                }
                let folder = group.join(year);
                for (file, is_folder) in self.entries(&folder) {
                    let relative = folder.join(file);
                    match (is_folder, Place::of_relative(&relative)) {
                        (false, Ok(place)) => {
                            let days = self.listing.by_date.entry(place.date).or_default();
                            days.push(place);
                        }
                        (false, Err(skip)) => self.skip(skip),
                        (true, _) => self.skip(Skip::Misnamed),
                    }
                }
            }
        }
    }

    fn skip(&mut self, skip: Skip) {
        *self.listing.skipped.entry(skip).or_default() += 1;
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
            Ok(mut found) => {
                found.sort();
                found
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(_) => {
                self.listing.unreadable.push(folder.to_path_buf());
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/scan/candles.rs"]
mod tests;

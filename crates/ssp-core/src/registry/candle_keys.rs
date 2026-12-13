use crate::archive::chain::columns::Side;
use crate::archive::layout::Underlying;
use crate::candles::error::CandleFileError;
use crate::candles::header::{CandleHeader, Instrument};
use crate::candles::names::{DAY_FILE_SUFFIX, Place, Segment, Timeframe, folder_name};
use crate::candles::read::{Rows, candle_header, read_candles, read_chain};
use crate::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use crate::registry::key::{Index, Key, is_stock_option_symbol, is_tradingsymbol};
use crate::registry::record::{Batch, DayRecord, SegmentRecord};
use crate::registry::register::Assigner;
use crate::registry::table::Registry;
use std::collections::BTreeSet;
use std::path::Path;
use time::Date;

const SIDES: [Side; 2] = [Side::Call, Side::Put];
const VIX_SYMBOL: &str = "NSE:INDIAVIX-INDEX";
const EQUITY_SUFFIX: &str = "-EQ";
const INDEX_KIND: &str = "index";
const EQUITY_KIND: &str = "equity";
const FUTURE_KIND: &str = "future";
const OPTION_KIND: &str = "option";
pub const OHLC: &str = "OHLC";
pub const OTHER_EXCHANGE: &str = "the file's exchange is not the one the classifier gives";
pub const OTHER_KIND: &str = "an instrument's kind, expiry, strike or side does not fit its folder";
pub const OTHER_VIX: &str = "the chain names a VIX other than NSE:INDIAVIX-INDEX";
pub const NOT_A_TRADINGSYMBOL: &str = "a stock's symbol is not <exchange>:<tradingsymbol>-EQ";
pub const STOCK_OPTION: &str = "a stock's option whose tradingsymbol is not capital letters and digits has no key the previous release reads (SID-5, rule 9)";
pub const VIX_DERIVATIVE: &str = "India VIX has no option or future key";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LeftOut {
    #[error("the candle reader refuses the file: {0}")]
    Refused(CandleFileError),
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

impl LeftOut {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Refused(_) => "refused",
            Self::Unclassified(_) | Self::NoIndexChain(_) => "unclassified",
            Self::NoKey(_) => "no_key",
        }
    }
}

enum Holder {
    Index(Index),
    Stock(String),
}

pub struct StockEvidence<'r> {
    root: &'r Path,
    held: Option<(Date, BTreeSet<String>)>,
}

impl<'r> StockEvidence<'r> {
    pub fn new(root: &'r Path) -> Self {
        Self { root, held: None }
    }

    fn listed(&mut self, date: Date) -> &BTreeSet<String> {
        if self.held.as_ref().is_none_or(|(held, _)| *held != date) {
            self.held = Some((date, read_stocks(self.root, date)));
        }
        &self
            .held
            .as_ref()
            .expect("the day's stocks were just read")
            .1
    }
}

fn read_stocks(root: &Path, date: Date) -> BTreeSet<String> {
    let exchange = stock_exchange();
    let mut stocks = BTreeSet::new();
    for timeframe in Timeframe::every() {
        let place = Place {
            timeframe,
            segment: Segment::Equity,
            exchange,
            folder: None,
            date,
        };
        if !root.join(place.relative()).is_file() {
            continue;
        }
        if let Ok(header) = candle_header(root, &place) {
            let listed = header.instruments.iter();
            stocks.extend(listed.filter_map(|item| tradingsymbol_of(item, exchange)));
        }
    }
    stocks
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

pub fn derive_candle(
    root: &Path,
    place: &Place,
    registry: &Registry,
    stocks: &mut StockEvidence<'_>,
) -> Result<Batch, LeftOut> {
    let (keys, day) = candle_keys(root, place, stocks)?;
    Ok(assign(keys, day, &mut Assigner::new(registry)))
}

pub(crate) fn assign(keys: Vec<Key>, mut day: DayRecord, assigner: &mut Assigner<'_>) -> Batch {
    let ids: BTreeSet<u32> = keys.into_iter().map(|key| assigner.id_of(key)).collect();
    day.ids = ids.into_iter().collect();
    Batch {
        keys: assigner.take_added(),
        attributes: Vec::new(),
        day,
    }
}

pub(crate) fn candle_keys(
    root: &Path,
    place: &Place,
    stocks: &mut StockEvidence<'_>,
) -> Result<(Vec<Key>, DayRecord), LeftOut> {
    let folder = place.folder.clone().unwrap_or_default();
    let unclassified = || LeftOut::Unclassified(folder.clone());
    match place.segment {
        Segment::Index if folder == INDIA_VIX => {
            let key = vix_key(place.exchange)?;
            listed_keys(root, place, |header| same_key(header, &key))
        }
        Segment::Index => {
            let index = classified(&folder, place.exchange)?.ok_or_else(unclassified)?;
            let key = Key::IndexSpot(index);
            listed_keys(root, place, |header| same_key(header, &key))
        }
        Segment::Chain => match classified(&folder, place.exchange)? {
            Some(index) => chain_keys(root, place, Holder::Index(index)),
            None => {
                let no_chain = || LeftOut::NoIndexChain(folder.clone());
                if stock_exchange() != place.exchange {
                    return Err(no_chain());
                }
                let stock = listed_stock(stocks, place.date, &folder).ok_or_else(no_chain)?;
                if !is_stock_option_symbol(&stock) {
                    return Err(LeftOut::NoKey(STOCK_OPTION));
                }
                chain_keys(root, place, Holder::Stock(stock))
            }
        },
        Segment::Equity if stock_exchange() != place.exchange => {
            Err(LeftOut::NoKey(OTHER_EXCHANGE))
        }
        Segment::Equity => listed_keys(root, place, |header| stock_keys(header, place.exchange)),
        Segment::Futures | Segment::Fno => {
            let holder = match classified(&folder, place.exchange)? {
                Some(index) => Holder::Index(index),
                None if stock_exchange() != place.exchange => return Err(unclassified()),
                None => Holder::Stock(
                    listed_stock(stocks, place.date, &folder).ok_or_else(unclassified)?,
                ),
            };
            listed_keys(root, place, |header| derivative_keys(header, &holder))
        }
    }
}

fn listed_stock(stocks: &mut StockEvidence<'_>, date: Date, folder: &str) -> Option<String> {
    let listed = stocks.listed(date);
    listed
        .iter()
        .find(|stock| folder_name(stock) == folder)
        .cloned()
}

fn classified(folder: &str, exchange: Exchange) -> Result<Option<Index>, LeftOut> {
    if folder == INDIA_VIX {
        return Err(LeftOut::NoKey(VIX_DERIVATIVE));
    }
    match Underlying::from_name(folder).and_then(Index::classified) {
        Some(index) if index.exchange != exchange => Err(LeftOut::NoKey(OTHER_EXCHANGE)),
        found => Ok(found),
    }
}

fn vix_key(exchange: Exchange) -> Result<Key, LeftOut> {
    match exchange_of(UnderlyingKind::Index, INDIA_VIX) == Some(exchange) {
        true => Ok(Key::IndiaVix),
        false => Err(LeftOut::NoKey(OTHER_EXCHANGE)),
    }
}

fn stock_exchange() -> Exchange {
    exchange_of(UnderlyingKind::Stock, "").expect("the classifier has one rule for every stock")
}

fn chain_keys(
    root: &Path,
    place: &Place,
    holder: Holder,
) -> Result<(Vec<Key>, DayRecord), LeftOut> {
    let day = read_chain(root, place).map_err(LeftOut::Refused)?;
    let header = &day.header;
    if header.vix_symbol != VIX_SYMBOL {
        return Err(LeftOut::NoKey(OTHER_VIX));
    }
    let expiry = header.expiry_date;
    let (spot, option): (Key, Box<dyn Fn(i64, Side) -> Key>) = match holder {
        Holder::Index(index) => (
            Key::IndexSpot(index),
            Box::new(move |strike_paise, side| Key::IndexOption {
                index,
                expiry,
                strike_paise,
                side,
            }),
        ),
        Holder::Stock(symbol) if symbol != header.underlying => {
            return Err(LeftOut::Unclassified(header.underlying.clone()));
        }
        Holder::Stock(symbol) => (
            Key::Stock {
                symbol: symbol.clone(),
            },
            Box::new(move |strike_paise, side| Key::StockOption {
                symbol: symbol.clone(),
                expiry,
                strike_paise,
                side,
            }),
        ),
    };
    let mut keys = vec![spot, Key::IndiaVix];
    if let Some(frame) = day.reading.frames.first() {
        for &strike_paise in &frame.strikes {
            keys.extend(SIDES.map(|side| option(strike_paise, side)));
        }
    }
    let reading = &day.reading;
    let (frames, refused) = (reading.frames.len(), reading.refused_frames());
    let record = day_record(place, header.schema_version, frames, refused);
    Ok((
        keys,
        DayRecord {
            expiry_date: Some(header.expiry_date),
            ..record
        },
    ))
}

fn listed_keys(
    root: &Path,
    place: &Place,
    keys_of: impl FnOnce(&CandleHeader) -> Result<Vec<Key>, LeftOut>,
) -> Result<(Vec<Key>, DayRecord), LeftOut> {
    let day = read_candles(root, place, Rows::Symbols(&[])).map_err(LeftOut::Refused)?;
    let keys = keys_of(&day.header)?;
    let reading = &day.reading;
    let (frames, refused) = (reading.frames.len(), reading.refused_frames());
    Ok((
        keys,
        day_record(place, day.header.schema_version, frames, refused),
    ))
}

fn same_key(header: &CandleHeader, key: &Key) -> Result<Vec<Key>, LeftOut> {
    header
        .instruments
        .iter()
        .map(|item| match item.kind == INDEX_KIND && plain(item) {
            true => Ok(key.clone()),
            false => Err(LeftOut::NoKey(OTHER_KIND)),
        })
        .collect()
}

fn stock_keys(header: &CandleHeader, exchange: Exchange) -> Result<Vec<Key>, LeftOut> {
    header
        .instruments
        .iter()
        .filter(|item| !other_series(item, exchange))
        .map(|item| {
            if item.kind != EQUITY_KIND || !plain(item) {
                return Err(LeftOut::NoKey(OTHER_KIND));
            }
            let symbol =
                tradingsymbol_of(item, exchange).ok_or(LeftOut::NoKey(NOT_A_TRADINGSYMBOL))?;
            Ok(Key::Stock { symbol })
        })
        .collect()
}

fn other_series(item: &Instrument, exchange: Exchange) -> bool {
    let named = item
        .symbol
        .strip_prefix(exchange.name())
        .and_then(|rest| rest.strip_prefix(':'));
    item.kind == EQUITY_KIND && named.is_some_and(|named| !named.ends_with(EQUITY_SUFFIX))
}

fn derivative_keys(header: &CandleHeader, holder: &Holder) -> Result<Vec<Key>, LeftOut> {
    if let Holder::Stock(stock) = holder
        && *stock != header.name
    {
        return Err(LeftOut::Unclassified(header.name.clone()));
    }
    header
        .instruments
        .iter()
        .map(|item| derivative(item, holder))
        .collect()
}

fn derivative(item: &Instrument, holder: &Holder) -> Result<Key, LeftOut> {
    let other = || LeftOut::NoKey(OTHER_KIND);
    let expiry = item.expiry.ok_or_else(other)?;
    let side = match item.side.as_str() {
        "CE" => Some(Side::Call),
        "PE" => Some(Side::Put),
        "" => None,
        _ => return Err(other()),
    };
    match (item.kind.as_str(), side, holder) {
        (FUTURE_KIND, None, _) if item.strike_paise != 0 => Err(other()),
        (FUTURE_KIND, None, Holder::Index(index)) => Ok(Key::IndexFuture {
            index: *index,
            expiry,
        }),
        (FUTURE_KIND, None, Holder::Stock(symbol)) => Ok(Key::StockFuture {
            symbol: symbol.clone(),
            expiry,
        }),
        (OPTION_KIND, Some(_), Holder::Stock(symbol)) if !is_stock_option_symbol(symbol) => {
            Err(LeftOut::NoKey(STOCK_OPTION))
        }
        (OPTION_KIND, Some(side), Holder::Stock(symbol)) if item.strike_paise > 0 => {
            Ok(Key::StockOption {
                symbol: symbol.clone(),
                expiry,
                strike_paise: item.strike_paise,
                side,
            })
        }
        (OPTION_KIND, Some(side), Holder::Index(index)) if item.strike_paise > 0 => {
            Ok(Key::IndexOption {
                index: *index,
                expiry,
                strike_paise: item.strike_paise,
                side,
            })
        }
        _ => Err(other()),
    }
}

fn plain(item: &Instrument) -> bool {
    item.expiry.is_none() && item.strike_paise == 0 && item.side.is_empty()
}

fn tradingsymbol_of(item: &Instrument, exchange: Exchange) -> Option<String> {
    if item.kind != EQUITY_KIND {
        return None;
    }
    let named = item
        .symbol
        .strip_prefix(exchange.name())?
        .strip_prefix(':')?;
    let symbol = named.strip_suffix(EQUITY_SUFFIX)?;
    is_tradingsymbol(symbol).then(|| symbol.to_string())
}

fn day_record(place: &Place, schema_version: u32, frames: usize, refused: u64) -> DayRecord {
    DayRecord {
        date: place.date,
        source: candle_source(place),
        segments: vec![SegmentRecord {
            name: format!("{}{DAY_FILE_SUFFIX}", place.date),
            schema_version,
            frames: frames as u64,
            tickvault_rate: f64::NAN,
        }],
        expiry_date: None,
        frames: frames as u64,
        duplicates: 0,
        refused,
        axis_untrusted: false,
        ids: Vec::new(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/candle_keys.rs"]
mod tests;

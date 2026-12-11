use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, Timeframe};
use crate::candles::read::candle_header;
use crate::exchange::Exchange;
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

const EQUITY_KIND: &str = "equity";
const EQUITY_SUFFIX: &str = "-EQ";
const WORD_BITS: usize = 64;

pub fn equity_place(exchange: Exchange, date: Date) -> Place {
    Place {
        timeframe: Timeframe::MINUTE,
        segment: Segment::Equity,
        exchange,
        folder: None,
        date,
    }
}

pub fn equity_stocks(
    root: &Path,
    exchange: Exchange,
    date: Date,
) -> Result<Vec<String>, CandleFileError> {
    let header = candle_header(root, &equity_place(exchange, date))?;
    let prefix = format!("{}:", exchange.name());
    let stocks = header
        .instruments
        .iter()
        .filter(|instrument| instrument.kind == EQUITY_KIND)
        .filter_map(|instrument| {
            let named = instrument.symbol.strip_prefix(&prefix)?;
            named.strip_suffix(EQUITY_SUFFIX).map(str::to_string)
        });
    Ok(stocks.collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held<'a> {
    Listed,
    NotListed,
    Refused(&'a str),
    Unread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Listing {
    Listed(Vec<u64>),
    Refused(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EquityLists {
    names: Vec<String>,
    ids: BTreeMap<String, usize>,
    days: BTreeMap<Date, Listing>,
}

impl EquityLists {
    pub fn is_read(&self, date: Date) -> bool {
        self.days.contains_key(&date)
    }

    pub fn knows(&self, stock: &str) -> bool {
        self.ids.contains_key(stock)
    }

    pub fn record(&mut self, date: Date, read: Result<Vec<String>, CandleFileError>) {
        let listing = match read {
            Ok(stocks) => {
                let mut words = Vec::new();
                for stock in stocks {
                    let id = self.id_of(stock);
                    if words.len() <= id / WORD_BITS {
                        words.resize(id / WORD_BITS + 1, 0);
                    }
                    words[id / WORD_BITS] |= 1 << (id % WORD_BITS);
                }
                words.shrink_to_fit();
                Listing::Listed(words)
            }
            Err(error) => Listing::Refused(error.to_string()),
        };
        self.days.insert(date, listing);
    }

    pub fn held(&self, date: Date, stock: &str) -> Held<'_> {
        match self.days.get(&date) {
            None => Held::Unread,
            Some(Listing::Refused(reason)) => Held::Refused(reason),
            Some(Listing::Listed(words)) => match self.ids.get(stock) {
                Some(id) if is_set(words, *id) => Held::Listed,
                _ => Held::NotListed,
            },
        }
    }

    pub fn listed_where(&self, keep: impl Fn(Date) -> bool) -> Vec<String> {
        let mut seen = vec![false; self.names.len()];
        for (date, listing) in &self.days {
            if let (true, Listing::Listed(words)) = (keep(*date), listing) {
                for (id, found) in seen.iter_mut().enumerate() {
                    *found |= is_set(words, id);
                }
            }
        }
        let mut listed: Vec<String> = self
            .names
            .iter()
            .zip(seen)
            .filter(|(_, found)| *found)
            .map(|(name, _)| name.clone())
            .collect();
        listed.sort();
        listed
    }

    fn id_of(&mut self, stock: String) -> usize {
        if let Some(id) = self.ids.get(&stock) {
            return *id;
        }
        let id = self.names.len();
        self.names.push(stock.clone());
        self.ids.insert(stock, id);
        id
    }
}

fn is_set(words: &[u64], id: usize) -> bool {
    words
        .get(id / WORD_BITS)
        .is_some_and(|word| word & (1 << (id % WORD_BITS)) != 0)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/equity.rs"]
mod tests;

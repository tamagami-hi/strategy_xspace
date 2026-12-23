use super::FeedError;
use super::candle_files::CandleFiles;
use crate::candles::equity::{equity_place, equity_stocks};
use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::read::{candle_header, chain_header, read_chain};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::instrument::{Exchange as KeyExchange, InstrumentKey, Kind, OptionSide};
use std::collections::BTreeSet;
use time::{Date, Duration};

pub const LOOK_BACK_DAYS: i64 = 100;
const FUTURE_KIND: &str = "future";
const SIDES: [OptionSide; 2] = [OptionSide::Ce, OptionSide::Pe];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Day(Date),
    Expiry(Date),
}

#[derive(Debug, Clone, Copy)]
struct Underlier<'a> {
    name: &'a str,
    venue: Exchange,
    index: bool,
}

impl Underlier<'_> {
    fn of(name: &str) -> Option<Underlier<'_>> {
        if let Some(venue) = exchange_of(UnderlyingKind::Index, name) {
            return Some(Underlier {
                name,
                venue,
                index: true,
            });
        }
        let venue = exchange_of(UnderlyingKind::Stock, name)?;
        Some(Underlier {
            name,
            venue,
            index: false,
        })
    }

    fn place(&self, segment: Segment, date: Date) -> Place {
        Place {
            timeframe: Timeframe::MINUTE,
            segment,
            exchange: self.venue,
            folder: Some(folder_name(self.name)),
            date,
        }
    }

    fn key(
        &self,
        kind: Kind,
        expiry: Option<Date>,
        strike: i64,
        side: OptionSide,
    ) -> Option<InstrumentKey> {
        let exchange = match kind.is_derivative() {
            true => KeyExchange::derivatives(self.venue),
            false => KeyExchange::cash(self.venue),
        };
        InstrumentKey::new(kind, exchange, self.name, expiry, strike, side).ok()
    }

    fn future(&self) -> Kind {
        if self.index { Kind::Fut } else { Kind::Sfut }
    }

    fn option(&self) -> Kind {
        if self.index { Kind::Opt } else { Kind::Sopt }
    }
}

impl CandleFiles {
    pub fn listed_keys(
        &self,
        name: &str,
        asked: Asked,
        stock_listed: &dyn Fn(Date) -> bool,
    ) -> Result<BTreeSet<InstrumentKey>, FeedError> {
        let Some(under) = Underlier::of(name) else {
            return Ok(BTreeSet::new());
        };
        let mut keys = BTreeSet::new();
        match asked {
            Asked::Day(date) => {
                let spot = match under.index {
                    true => self.is_held(&under.place(Segment::Index, date).relative())?,
                    false => stock_listed(date),
                };
                let kind = if under.index { Kind::Idx } else { Kind::Eq };
                keys.extend(
                    spot.then(|| under.key(kind, None, 0, OptionSide::None))
                        .flatten(),
                );
                self.futures_of(under, date, None, &mut keys)?;
                self.options_of(under, date, None, &mut keys)?;
            }
            Asked::Expiry(expiry) => {
                let days = self.run_of(under, expiry)?;
                for date in &days {
                    self.options_of(under, *date, Some(expiry), &mut keys)?;
                }
                if let Some(last) = days.first() {
                    self.futures_of(under, *last, Some(expiry), &mut keys)?;
                }
            }
        }
        Ok(keys)
    }

    pub fn holds_key(&self, key: &InstrumentKey, stock_known: bool) -> Result<bool, FeedError> {
        let Some(known) = Underlier::of(key.name()) else {
            return Ok(false);
        };
        let under = Underlier {
            venue: key.venue(),
            ..known
        };
        match key.kind() {
            Kind::Idx => {
                let group = self
                    .root
                    .join(Timeframe::MINUTE.folder())
                    .join(Segment::Index.folder())
                    .join(under.venue.name())
                    .join(folder_name(under.name));
                Ok(under.index && group.is_dir())
            }
            Kind::Eq => Ok(!under.index && under.venue == known.venue && stock_known),
            _ => {
                let Some(expiry) = key.expiry() else {
                    return Ok(false);
                };
                for date in back_from(expiry) {
                    let mut keys = BTreeSet::new();
                    match key.kind().is_option() {
                        true => {
                            let place = under.place(Segment::Chain, date);
                            if !self.is_held(&place.relative())? {
                                continue;
                            }
                            let header = chain_header(&self.root, &place)
                                .map_err(|e| refused(&place, &e))?;
                            if header.expiry_date < expiry {
                                return Ok(false);
                            }
                            self.options_of(under, date, Some(expiry), &mut keys)?;
                        }
                        false => self.futures_of(under, date, Some(expiry), &mut keys)?,
                    }
                    if keys.contains(key) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }

    fn run_of(&self, under: Underlier<'_>, expiry: Date) -> Result<Vec<Date>, FeedError> {
        let mut days = Vec::new();
        let mut date = expiry;
        let mut misses = 0;
        while misses < LOOK_BACK_DAYS {
            let place = under.place(Segment::Chain, date);
            if self.is_held(&place.relative())? {
                let header = chain_header(&self.root, &place).map_err(|e| refused(&place, &e))?;
                if header.expiry_date < expiry {
                    break;
                }
                if header.expiry_date == expiry {
                    days.push(date);
                    misses = 0;
                } else {
                    misses += 1;
                }
            } else {
                misses += 1;
            }
            date = match date.previous_day() {
                Some(previous) => previous,
                None => break,
            };
        }
        Ok(days)
    }

    fn futures_of(
        &self,
        under: Underlier<'_>,
        date: Date,
        expiry: Option<Date>,
        keys: &mut BTreeSet<InstrumentKey>,
    ) -> Result<(), FeedError> {
        let place = under.place(Segment::Futures, date);
        if !self.is_held(&place.relative())? {
            return Ok(());
        }
        let header = candle_header(&self.root, &place).map_err(|e| refused(&place, &e))?;
        let listed = header
            .instruments
            .iter()
            .filter(|item| item.kind == FUTURE_KIND)
            .filter_map(|item| item.expiry)
            .filter(|held| expiry.is_none_or(|expiry| *held == expiry));
        keys.extend(
            listed.filter_map(|held| under.key(under.future(), Some(held), 0, OptionSide::None)),
        );
        Ok(())
    }

    fn options_of(
        &self,
        under: Underlier<'_>,
        date: Date,
        expiry: Option<Date>,
        keys: &mut BTreeSet<InstrumentKey>,
    ) -> Result<(), FeedError> {
        let place = under.place(Segment::Chain, date);
        if !self.is_held(&place.relative())? {
            return Ok(());
        }
        let header = chain_header(&self.root, &place).map_err(|e| refused(&place, &e))?;
        if expiry.is_some_and(|expiry| expiry != header.expiry_date) {
            return Ok(());
        }
        let chain = read_chain(&self.root, &place).map_err(|e| refused(&place, &e))?;
        let Some(first) = chain.reading.frames.first() else {
            return Ok(());
        };
        for strike in &first.strikes {
            for side in SIDES {
                keys.extend(under.key(under.option(), Some(header.expiry_date), *strike, side));
            }
        }
        Ok(())
    }

    pub fn lists_stock(&self, name: &str, date: Date) -> Result<bool, FeedError> {
        let Some(under) = Underlier::of(name).filter(|under| !under.index) else {
            return Ok(false);
        };
        let place = equity_place(under.venue, date);
        if !self.is_held(&place.relative())? {
            return Ok(false);
        }
        let stocks =
            equity_stocks(&self.root, under.venue, date).map_err(|e| refused(&place, &e))?;
        Ok(stocks.iter().any(|stock| stock == name))
    }
}

fn back_from(expiry: Date) -> impl Iterator<Item = Date> {
    (0..LOOK_BACK_DAYS).filter_map(move |days| expiry.checked_sub(Duration::days(days)))
}

fn refused(place: &Place, error: &CandleFileError) -> FeedError {
    FeedError::SourceRefused(format!(
        "{} on {} is refused: {error}",
        place.relative().display(),
        place.date
    ))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candle_keys.rs"]
mod tests;

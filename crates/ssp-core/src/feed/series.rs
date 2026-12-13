use super::address::{Instrument, Origin};
use super::field::Field;
use super::page::{Filling, Page, Position};
use super::read_archive::read_archive;
use super::read_store::{PASS_BYTES, members_of, read_store};
use super::{Feed, FeedError};
use crate::archive::chain::columns::Side;
use crate::archive::chain::header::{IST, ist_date};
use crate::registry::key::Key;
use crate::store::publication::Catalog;
use crate::store::read::StoredSource;
use std::collections::BTreeMap;
use std::ops::ControlFlow;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Level {
    pub bid_price: Option<i64>,
    pub bid_qty: Option<u64>,
    pub bid_orders: Option<u64>,
    pub ask_price: Option<i64>,
    pub ask_qty: Option<u64>,
    pub ask_orders: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Price(i64),
    Quantity(u64),
    Depth(Vec<Level>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub timestamp_ms: u64,
    pub instrument: usize,
    pub values: Vec<Option<Value>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub instrument: Instrument,
    pub origin: Origin,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub from_ms: u64,
    pub to_ms: u64,
    pub allow_untrusted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub from_ms: u64,
    pub to_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Read {
    pub rows: Vec<Row>,
    pub gaps: Vec<Gap>,
    pub stored: bool,
    pub axis_untrusted: bool,
    pub next: Option<Position>,
}

pub(super) struct Walk<'a> {
    pub(super) feed: &'a Feed,
    pub(super) origin: Origin,
    pub(super) date: Date,
    pub(super) group: &'a [&'a Asked],
    pub(super) range: Range,
    pub(super) resume_ms: u64,
    pub(super) pass_bytes: usize,
    pub(super) latest_only: bool,
}

pub(super) struct Facts {
    pub(super) gaps: Vec<Gap>,
    pub(super) stored: bool,
    pub(super) axis_untrusted: bool,
}

pub(super) type Sink<'a> = dyn FnMut(Row) -> ControlFlow<()> + 'a;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Selector {
    Spot,
    Vix,
    Option {
        expiry: Date,
        strike_paise: i64,
        side: Side,
    },
    Leg {
        symbol: String,
        expiry: Option<Date>,
    },
}

impl Selector {
    pub(super) fn of(key: &Key, origin: Origin) -> Self {
        match (key, origin) {
            (Key::IndexSpot(_), Origin::Chain(_)) => Self::Spot,
            (Key::IndiaVix, _) => Self::Vix,
            (
                Key::IndexOption {
                    expiry,
                    strike_paise,
                    side,
                    ..
                }
                | Key::StockOption {
                    expiry,
                    strike_paise,
                    side,
                    ..
                },
                _,
            ) => Self::Option {
                expiry: *expiry,
                strike_paise: *strike_paise,
                side: *side,
            },
            (Key::IndexSpot(index), _) => Self::Leg {
                symbol: index.underlying.name().to_string(),
                expiry: None,
            },
            (Key::IndexFuture { index, expiry }, _) => Self::Leg {
                symbol: index.underlying.name().to_string(),
                expiry: Some(*expiry),
            },
            (Key::Stock { symbol }, _) => Self::Leg {
                symbol: symbol.clone(),
                expiry: None,
            },
            (Key::StockFuture { symbol, expiry, .. }, _) => Self::Leg {
                symbol: symbol.clone(),
                expiry: Some(*expiry),
            },
        }
    }
}

pub(super) fn gaps_of(seconds: impl Iterator<Item = u64>) -> Vec<Gap> {
    let mut gaps = Vec::new();
    let mut previous: Option<u64> = None;
    for second in seconds {
        if let Some(last) = previous
            && second > last + 1
        {
            gaps.push(Gap {
                from_ms: (last + 1) * 1000,
                to_ms: second * 1000 - 1,
            });
        }
        previous = Some(second);
    }
    gaps
}

pub(super) fn date_of(range: &Range) -> Result<Date, FeedError> {
    let date = |ms| ist_date(ms).ok_or_else(|| FeedError::BadTime(format!("{ms} is out of range")));
    let (from, to) = (date(range.from_ms)?, date(range.to_ms)?);
    if range.from_ms > range.to_ms {
        return Err(FeedError::BadTime("from is after to".to_string()));
    }
    if from != to {
        return Err(FeedError::SpanTooLarge(
            "seconds: at most 1 day per request".to_string(),
        ));
    }
    Ok(from)
}

impl Feed {
    pub fn stored_source(&self, origin: Origin, date: Date) -> Option<StoredSource> {
        let store = self.store.as_ref()?;
        let source = origin.qualifier();
        let catalog = Catalog::open(&store.cache, store.limit).ok()?;
        let place = catalog.locate(date, &source, &self.archive, true).ok()??;
        StoredSource::open(place, &source, date, store.limit).ok()
    }

    pub fn check_range(&self, origins: &[Origin], range: Range) -> Result<(), FeedError> {
        let date = date_of(&range)?;
        for origin in origins {
            let days = self.days(*origin, date, date)?;
            let day = days.first().ok_or_else(|| {
                FeedError::NoData(format!("{} has no archived {date}", origin.name()))
            })?;
            if day.axis_untrusted && !range.allow_untrusted {
                return Err(FeedError::AxisUntrusted(format!(
                    "{date} {} needs allow_untrusted=1",
                    origin.name()
                )));
            }
        }
        Ok(())
    }

    pub fn read(&self, asked: &[Asked], range: Range) -> Result<Read, FeedError> {
        self.read_page(asked, range, Page::WHOLE)
    }

    pub fn read_page(&self, asked: &[Asked], range: Range, page: Page) -> Result<Read, FeedError> {
        let date = date_of(&range)?;
        let mut read = Read {
            stored: true,
            ..Read::default()
        };
        let mut more = false;
        for (origin, members) in groups(asked) {
            let group: Vec<&Asked> = members.iter().map(|at| &asked[*at]).collect();
            let walk = Walk {
                feed: self,
                origin,
                date,
                group: &group,
                range,
                resume_ms: page.resume_ms(),
                pass_bytes: page.bytes.min(PASS_BYTES),
                latest_only: false,
            };
            let mut filling = Filling::new(page, &members);
            let facts = walk_group(&walk, &mut |row| filling.take(row))?;
            let (rows, stopped) = filling.finish();
            read.stored &= facts.stored;
            read.axis_untrusted |= facts.axis_untrusted;
            read.gaps.extend(facts.gaps);
            read.rows.extend(rows);
            read.rows.sort_by_key(Row::position);
            more |= page.cut(&mut read.rows) || stopped;
        }
        read.gaps.sort_by_key(|gap| (gap.from_ms, gap.to_ms));
        read.gaps.dedup();
        read.next = read.rows.last().filter(|_| more).map(Row::position);
        Ok(read)
    }

    pub fn snapshot(
        &self,
        asked: &[Asked],
        ts_ms: u64,
        allow_untrusted: bool,
    ) -> Result<Snapshot, FeedError> {
        self.latest_at(asked, ts_ms, allow_untrusted, PASS_BYTES)
    }

    pub(super) fn latest_at(
        &self,
        asked: &[Asked],
        ts_ms: u64,
        allow_untrusted: bool,
        pass_bytes: usize,
    ) -> Result<Snapshot, FeedError> {
        let date = ist_date(ts_ms)
            .ok_or_else(|| FeedError::BadTime(format!("{ts_ms} is out of range")))?;
        let start = (date.midnight().assume_offset(IST).unix_timestamp() * 1000) as u64;
        let range = Range {
            from_ms: start,
            to_ms: ts_ms,
            allow_untrusted,
        };
        let mut snapshot = Snapshot {
            latest: asked
                .iter()
                .map(|one| vec![None; one.fields.len()])
                .collect(),
            stored: true,
            axis_untrusted: false,
        };
        for (origin, members) in groups(asked) {
            let group: Vec<&Asked> = members.iter().map(|at| &asked[*at]).collect();
            let walk = Walk {
                feed: self,
                origin,
                date,
                group: &group,
                range,
                resume_ms: 0,
                pass_bytes,
                latest_only: true,
            };
            let latest = &mut snapshot.latest;
            let facts = walk_group(&walk, &mut |row| {
                let held = &mut latest[members[row.instrument]];
                for (slot, value) in row.values.into_iter().enumerate() {
                    if let Some(value) = value {
                        held[slot] = Some((row.timestamp_ms, value));
                    }
                }
                ControlFlow::Continue(())
            })?;
            snapshot.stored &= facts.stored;
            snapshot.axis_untrusted |= facts.axis_untrusted;
        }
        Ok(snapshot)
    }
}

fn groups(asked: &[Asked]) -> impl Iterator<Item = (Origin, Vec<usize>)> {
    let mut origins: BTreeMap<String, (Origin, Vec<usize>)> = BTreeMap::new();
    for (at, one) in asked.iter().enumerate() {
        origins
            .entry(one.origin.name())
            .or_insert((one.origin, Vec::new()))
            .1
            .push(at);
    }
    origins.into_values()
}

pub(super) fn walk_group(walk: &Walk<'_>, sink: &mut Sink<'_>) -> Result<Facts, FeedError> {
    let stored = walk.feed.stored_source(walk.origin, walk.date);
    let held = stored
        .as_ref()
        .and_then(|stored| Some((stored, members_of(walk, stored)?)));
    let facts = match held {
        Some((stored, members)) => read_store(walk, stored, &members, sink)?,
        None => read_archive(walk, sink)?,
    };
    if facts.axis_untrusted && !walk.range.allow_untrusted {
        return Err(FeedError::AxisUntrusted(format!(
            "{} {} needs allow_untrusted=1",
            walk.date,
            walk.origin.name()
        )));
    }
    Ok(facts)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub latest: Vec<Vec<Option<(u64, Value)>>>,
    pub stored: bool,
    pub axis_untrusted: bool,
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/series.rs"]
pub(super) mod tests;

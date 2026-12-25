use crate::candles::chain::ChainFrame;
use crate::candles::frame::{Cell, VOLUME};
use crate::candles::names::Place;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::PathDayError;
use crate::candles::read::{ChainDay, Reading, Rows, read_candles};
use crate::candles::replay_day::stock_futures;
use crate::candles::stock_matrix::Minutes;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::splits::StockSplit;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;

const FUTURE_KIND: &str = "future";
const MOST_APART: f64 = 0.03;
const NEARER: f64 = 0.5;
const MILLIS: u64 = 1_000;
const NO_FUTURE: &str = "no future's price tells the scale of its shares that day";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ratio {
    new: i64,
    old: i64,
}

impl Ratio {
    const ONE: Self = Self { new: 1, old: 1 };

    fn of(new: i64, old: i64) -> Option<Self> {
        (new > 0 && old > 0).then_some(Self { new, old })
    }

    fn times(self, split: &StockSplit) -> Option<Self> {
        let new = i128::from(self.new) * i128::from(split.new_shares);
        let old = i128::from(self.old) * i128::from(split.old_shares);
        let common = divisor(new, old).max(1);
        let small = |value: i128| i64::try_from(value / common).ok();
        Self::of(small(new)?, small(old)?)
    }

    fn value(self) -> f64 {
        self.new as f64 / self.old as f64
    }
}

fn divisor(one: i128, other: i128) -> i128 {
    match other {
        0 => one,
        _ => divisor(other, one % other),
    }
}

fn rounded(value: i128, (times, over): (i64, i64)) -> i128 {
    let (times, over) = (i128::from(times), i128::from(over));
    (2 * value * times + over).div_euclid(2 * over)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsTraded {
    price: Ratio,
    shares: Ratio,
    pub through: Option<Date>,
}

impl AsTraded {
    const HELD: Self = Self {
        price: Ratio::ONE,
        shares: Ratio::ONE,
        through: None,
    };

    pub fn of_price(new: i64, old: i64) -> Option<Self> {
        Some(Self {
            price: Ratio::of(new, old)?,
            ..Self::HELD
        })
    }

    fn before(self, split: &StockSplit) -> Option<Self> {
        let shares = match split.event {
            None => self.shares.times(split)?,
            Some(_) => self.shares,
        };
        Some(Self {
            price: self.price.times(split)?,
            shares,
            through: Some(split.first_day),
        })
    }

    pub fn ratio(&self) -> (i64, i64) {
        (self.price.new, self.price.old)
    }

    pub fn price(&self, held: i64) -> i64 {
        let traded = rounded(i128::from(held), self.ratio());
        i64::try_from(traded).unwrap_or(i64::MAX)
    }

    fn volume(&self, held: u64) -> u64 {
        let traded = rounded(i128::from(held), (self.shares.old, self.shares.new));
        u64::try_from(traded).unwrap_or(u64::MAX)
    }

    pub fn minutes(&self, held: &Minutes) -> Minutes {
        let traded = held.iter().map(|(start, cell)| (*start, self.cell(cell)));
        traded.collect()
    }

    pub fn chain(&self, held: ChainDay) -> ChainDay {
        let frames = held.reading.frames.into_iter().map(|frame| ChainFrame {
            spot: self.cell(&frame.spot),
            ..frame
        });
        ChainDay {
            reading: Reading {
                frames: frames.collect(),
                ..held.reading
            },
            ..held
        }
    }

    pub fn cell(&self, held: &Cell) -> Cell {
        if !held.exists() || *self == Self::HELD {
            return *held;
        }
        Cell {
            open: self.price(held.open),
            high: self.price(held.high),
            low: self.price(held.low),
            close: self.price(held.close),
            volume: match held.flags & VOLUME {
                0 => held.volume,
                _ => self.volume(held.volume),
            },
            ..*held
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayScale {
    pub traded: AsTraded,
    pub known_late: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareScale {
    root: PathBuf,
    exchange: Exchange,
    splits: Arc<[StockSplit]>,
}

impl ShareScale {
    pub fn of(root: &Path, symbol: &str, rows: &[StockSplit]) -> Option<Self> {
        let own = rows.iter();
        let own = own.filter(|split| split.confirmed && split.symbol == symbol);
        let mut splits: Vec<StockSplit> = own.cloned().collect();
        splits.sort_by_key(|split| split.first_day);
        Some(Self {
            root: root.to_path_buf(),
            exchange: exchange_of(UnderlyingKind::Stock, symbol)?,
            splits: splits.into(),
        })
        .filter(|scale| !scale.splits.is_empty())
    }

    pub fn on(
        &self,
        date: Date,
        opens: impl Iterator<Item = (u64, i64)>,
    ) -> Result<Option<DayScale>, PathDayError> {
        let past = self.splits.partition_point(|split| split.first_day <= date);
        let ahead = &self.splits[past..];
        let Some(next) = ahead.first() else {
            return Ok(None);
        };
        let two_scales = |why: String| PathDayError::TwoScales(why);
        let place = stock_futures(&self.root, self.exchange, &next.symbol, date);
        let Some((expiry, future)) = front_future(&self.root, &place)? else {
            return Err(two_scales(next.before(NO_FUTURE)));
        };
        if next.first_day <= expiry {
            return Err(two_scales(next.on_two_scales()));
        }
        let mut first = None;
        let mut met = opens.filter_map(|(start, share)| {
            let share_from = *first.get_or_insert(start);
            let (share, future) = (share, *future.get(&start)?);
            (share > 0 && future > 0).then_some((share_from, start, future as f64 / share as f64))
        });
        let Some((share_from, start, ratio)) = met.next() else {
            return Err(two_scales(next.before(NO_FUTURE)));
        };
        let known = start / MILLIS + FrameGrid::MINUTE.point_seconds();
        match picked(ratio, ahead) {
            Some(traded) => Ok(Some(DayScale {
                traded,
                known_late: (start > share_from).then_some(known),
            })),
            None => Err(two_scales(next.before(&format!(
                "its future opened at {ratio:.3} times its share, which no confirmed split explains"
            )))),
        }
    }
}

fn picked(ratio: f64, ahead: &[StockSplit]) -> Option<AsTraded> {
    let products = ahead.iter().scan(AsTraded::HELD, |product, split| {
        *product = product.before(split)?;
        Some(*product)
    });
    let mut apart: Vec<(f64, AsTraded)> = std::iter::once(AsTraded::HELD)
        .chain(products)
        .map(|product| ((ratio / product.price.value()).ln().abs(), product))
        .collect();
    apart.sort_by(|one, other| one.0.total_cmp(&other.0));
    let (nearest, traded) = *apart.first()?;
    let is_alone = apart
        .get(1)
        .is_none_or(|(second, _)| nearest <= second * NEARER);
    (nearest <= MOST_APART && is_alone).then_some(traded)
}

type Opens = BTreeMap<u64, i64>;

fn front_future(root: &Path, place: &Place) -> Result<Option<(Date, Opens)>, PathDayError> {
    if !root.join(place.relative()).is_file() {
        return Ok(None);
    }
    let day = read_candles(root, place, Rows::All).map_err(|error| PathDayError::Refused {
        file: place.relative().display().to_string(),
        error,
    })?;
    let expiries = day.rows.iter().enumerate().filter_map(|(cell, row)| {
        let instrument = &day.header.instruments[*row];
        let expiry = instrument.expiry.filter(|expiry| *expiry >= place.date)?;
        (instrument.kind == FUTURE_KIND).then_some((expiry, cell))
    });
    Ok(expiries.min().map(|(expiry, cell)| {
        let frames = day.reading.frames.iter();
        let opens =
            frames.filter_map(|frame| Some((frame.timestamp_ms, frame.cells[cell].open()?)));
        (expiry, opens.collect())
    }))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/share_scale.rs"]
mod tests;

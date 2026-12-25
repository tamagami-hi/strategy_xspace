use crate::candles::chain::ChainFrame;
use crate::candles::frame::{Cell, VOLUME};
use crate::candles::read::{ChainDay, Reading};
use crate::candles::stock_matrix::Minutes;
use crate::splits::StockSplit;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ratio {
    new: i64,
    old: i64,
}

impl Ratio {
    pub(super) const ONE: Self = Self { new: 1, old: 1 };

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

    pub(super) fn over(self, split: &StockSplit) -> Option<Self> {
        let turned = Self {
            new: self.old,
            old: self.new,
        };
        let times = turned.times(split)?;
        Self::of(times.old, times.new)
    }

    pub(super) fn value(self) -> f64 {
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
    pub(super) price: Ratio,
    shares: Ratio,
    pub through: Option<Date>,
}

impl AsTraded {
    pub(super) const HELD: Self = Self {
        price: Ratio::ONE,
        shares: Ratio::ONE,
        through: None,
    };

    pub(super) fn priced(price: Ratio) -> Self {
        Self {
            price,
            ..Self::HELD
        }
    }

    pub fn of_price(new: i64, old: i64) -> Option<Self> {
        Ratio::of(new, old).map(Self::priced)
    }

    pub(super) fn before(self, split: &StockSplit) -> Option<Self> {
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

use crate::calendar::market::is_trading_day;
use crate::candles::as_traded::Ratio;
use crate::candles::names::Place;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::PathDayError;
use crate::candles::read::{Rows, read_candles};
use crate::candles::replay_day::stock_futures;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::splits::{LEAST_STEP, StockSplit};
use crate::tables::{HolidayRow, RiskFreeRateRow, rate_in_force};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;

pub use crate::candles::as_traded::AsTraded;

const FUTURE_KIND: &str = "future";
const MOST_APART: f64 = 0.03;
const MOST_OF_STEP: f64 = 1.0 / 3.0;
const WATCHED_SESSIONS: usize = 10;
const PPB: f64 = 1_000_000_000.0;
const YEAR_DAYS: f64 = 365.0;
const NO_FUTURE_BESIDE: &str = "no future's price tells the scale of that close";
const NO_RATE: &str =
    "no risk-free rate is in force that day, so what its future costs to carry is unknown";
const TOO_CLOSE: &str = "its factors stand too close together to be told apart over";
const MILLIS: u64 = 1_000;
const NO_FUTURE: &str = "no future's price tells the scale of its shares that day";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayScale {
    pub traded: AsTraded,
    pub known_late: Option<u64>,
}

fn last_watched(first_day: Date, holidays: &[HolidayRow]) -> Date {
    let from = std::iter::successors(Some(first_day), |day| day.next_day());
    let mut sessions = from.filter(|day| is_trading_day(holidays, Exchange::Nse, *day));
    sessions.nth(WATCHED_SESSIONS - 1).unwrap_or(first_day)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ScaleTables<'a> {
    pub rates: &'a [RiskFreeRateRow],
    pub holidays: &'a [HolidayRow],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareScale {
    root: PathBuf,
    exchange: Exchange,
    splits: Arc<[StockSplit]>,
    rates: Arc<[RiskFreeRateRow]>,
    holidays: Arc<[HolidayRow]>,
    watched_to: Arc<[Date]>,
}

impl ShareScale {
    pub fn of(
        root: &Path,
        symbol: &str,
        rows: &[StockSplit],
        tables: ScaleTables<'_>,
    ) -> Option<Self> {
        let own = rows.iter();
        let own = own.filter(|split| split.confirmed && split.symbol == symbol);
        let mut splits: Vec<StockSplit> = own.cloned().collect();
        splits.sort_by_key(|split| split.first_day);
        let watched = splits.iter();
        let watched = watched.map(|split| last_watched(split.first_day, tables.holidays));
        Some(Self {
            root: root.to_path_buf(),
            exchange: exchange_of(UnderlyingKind::Stock, symbol)?,
            rates: tables.rates.into(),
            holidays: tables.holidays.into(),
            watched_to: watched.collect(),
            splits: splits.into(),
        })
        .filter(|scale| !scale.splits.is_empty())
    }

    fn carry(&self, date: Date, expiry: Date) -> Option<f64> {
        let rate = rate_in_force(&self.rates, date)?.rate_ppb;
        Some(rate as f64 / PPB * (expiry - date).whole_days() as f64 / YEAR_DAYS)
    }

    fn sessions_between(&self, on: Date, date: Date) -> usize {
        let days = std::iter::successors(on.next_day(), |day| day.next_day());
        let days = days.take_while(|day| *day <= date);
        days.filter(|day| is_trading_day(&self.holidays, Exchange::Nse, *day))
            .count()
    }

    fn early(&self, date: Date, past: usize) -> Option<&StockSplit> {
        let last = past.checked_sub(1)?;
        (date <= self.watched_to[last]).then(|| &self.splits[last])
    }

    pub fn on(
        &self,
        date: Date,
        opens: impl Iterator<Item = (u64, i64)>,
    ) -> Result<Option<DayScale>, PathDayError> {
        let past = self.splits.partition_point(|split| split.first_day <= date);
        let (early, ahead) = (self.early(date, past), &self.splits[past..]);
        let Some(next) = ahead.first() else {
            return early.map_or(Ok(None), |early| self.dated_right(date, opens, early));
        };
        let two_scales = |why: String| PathDayError::TwoScales(next.unscaled(why));
        let place = stock_futures(&self.root, self.exchange, &next.symbol, date);
        let Some((expiry, future)) = front_future(&self.root, &place)? else {
            return Err(two_scales(next.before(NO_FUTURE)));
        };
        if next.first_day <= expiry {
            return Err(two_scales(next.on_two_scales()));
        }
        let Some(met) = Met::first(&future, opens) else {
            return Err(two_scales(next.before(NO_FUTURE)));
        };
        let Some(carry) = self.carry(date, expiry) else {
            return Err(two_scales(next.before(NO_RATE)));
        };
        match picked(met.ratio.ln() - carry, ahead, early) {
            Some(Picked::Traded(traded)) => Ok(Some(DayScale {
                traded,
                known_late: (met.start > met.share_from).then(|| met.known()),
            })),
            Some(Picked::Early(split)) => {
                Err(PathDayError::TwoScales(split.dated_too_early(met.ratio)))
            }
            None => Err(two_scales(next.before(&met.unexplained()))),
        }
    }

    pub fn carried(
        &self,
        (on, close): (Date, i64),
        date: Date,
        future: impl FnOnce() -> Option<(Date, i64)>,
    ) -> Option<Result<i64, String>> {
        let until = |day: Date| self.splits.partition_point(|split| split.first_day <= day);
        let since = &self.splits[until(on)..];
        let crossed = self.splits.get(until(on)..until(date))?;
        let next = crossed.first()?;
        let refused = |why: String| {
            let (symbol, words) = (&next.symbol, next.words());
            Err(format!(
                "{symbol}: its last close is of {on}, before its {words}; {why}"
            ))
        };
        let base = crossed
            .iter()
            .try_fold(Ratio::ONE, |ratio, split| ratio.over(split))?;
        let candidates: Vec<AsTraded> = products(AsTraded::priced(base), since).collect();
        let sessions = self.sessions_between(on, date);
        if closest_step(&candidates) < LEAST_STEP * (sessions as f64).sqrt() {
            let sessions = match sessions {
                1 => "1 session".to_string(),
                many => format!("{many} sessions"),
            };
            return Some(refused(format!("{TOO_CLOSE} {sessions}")));
        }
        let Some((expiry, future)) = future().filter(|_| close > 0) else {
            return Some(refused(NO_FUTURE_BESIDE.to_string()));
        };
        let Some(carry) = self.carry(date, expiry) else {
            return Some(refused(NO_RATE.to_string()));
        };
        let ratio = future as f64 / close as f64;
        let told = nearest(ratio.ln() - carry, &candidates);
        Some(match told {
            Some(at) => Ok(candidates[at].price(close)),
            None => refused(format!(
                "its future stands at {ratio:.3} times that close, which no confirmed split explains"
            )),
        })
    }

    pub fn crossed(&self, on: Date, date: Date) -> Option<&StockSplit> {
        let mut splits = self.splits.iter();
        splits.find(|split| on < split.first_day && split.first_day <= date)
    }

    fn dated_right(
        &self,
        date: Date,
        opens: impl Iterator<Item = (u64, i64)>,
        early: &StockSplit,
    ) -> Result<Option<DayScale>, PathDayError> {
        let place = stock_futures(&self.root, self.exchange, &early.symbol, date);
        let Some((expiry, future)) = front_future(&self.root, &place)? else {
            return Ok(None);
        };
        let Some(met) = Met::first(&future, opens) else {
            return Ok(None);
        };
        let unscaled = |why: &str| {
            let why = early.on_its_first_sessions(why);
            Err(PathDayError::TwoScales(early.unscaled(why)))
        };
        let Some(carry) = self.carry(date, expiry) else {
            return unscaled(NO_RATE);
        };
        match picked(met.ratio.ln() - carry, &[], Some(early)) {
            Some(Picked::Traded(_)) => Ok(None),
            Some(Picked::Early(split)) => {
                Err(PathDayError::TwoScales(split.dated_too_early(met.ratio)))
            }
            None => unscaled(&met.unexplained()),
        }
    }
}

struct Met {
    share_from: u64,
    start: u64,
    ratio: f64,
}

impl Met {
    fn first(future: &Opens, opens: impl Iterator<Item = (u64, i64)>) -> Option<Self> {
        let mut first = None;
        let mut met = opens.filter_map(|(start, share)| {
            let share_from = *first.get_or_insert(start);
            let future = *future.get(&start)?;
            (share > 0 && future > 0).then(|| Self {
                share_from,
                start,
                ratio: future as f64 / share as f64,
            })
        });
        met.next()
    }

    fn unexplained(&self) -> String {
        let ratio = self.ratio;
        format!(
            "its future opened at {ratio:.3} times its share, which no confirmed split explains"
        )
    }

    fn known(&self) -> u64 {
        self.start / MILLIS + FrameGrid::MINUTE.point_seconds()
    }
}

enum Picked<'s> {
    Traded(AsTraded),
    Early(&'s StockSplit),
}

fn products(from: AsTraded, ahead: &[StockSplit]) -> impl Iterator<Item = AsTraded> {
    let next = ahead.iter().scan(from, |product, split| {
        *product = product.before(split)?;
        Some(*product)
    });
    std::iter::once(from).chain(next)
}

fn picked<'s>(
    measured: f64,
    ahead: &[StockSplit],
    early: Option<&'s StockSplit>,
) -> Option<Picked<'s>> {
    let mut candidates: Vec<(AsTraded, Option<&StockSplit>)> = products(AsTraded::HELD, ahead)
        .map(|product| (product, None))
        .collect();
    if let Some((split, from)) =
        early.and_then(|split| Some((split, AsTraded::HELD.before(split)?)))
    {
        candidates.extend(products(from, ahead).map(|product| (product, Some(split))));
    }
    let scales: Vec<AsTraded> = candidates.iter().map(|(traded, _)| *traded).collect();
    let (traded, early) = candidates[nearest(measured, &scales)?];
    Some(early.map_or(Picked::Traded(traded), Picked::Early))
}

fn closest_step(candidates: &[AsTraded]) -> f64 {
    let mut scales: Vec<f64> = candidates
        .iter()
        .map(|traded| traded.price.value().ln())
        .collect();
    scales.sort_by(f64::total_cmp);
    let steps = scales.windows(2).map(|pair| pair[1] - pair[0]);
    steps
        .filter(|step| *step > 0.0)
        .fold(f64::INFINITY, f64::min)
}

fn nearest(measured: f64, candidates: &[AsTraded]) -> Option<usize> {
    let step = |one: &AsTraded, other: f64| (one.price.value().ln() - other).abs();
    let (at, traded) = candidates
        .iter()
        .enumerate()
        .min_by(|(_, one), (_, other)| step(one, measured).total_cmp(&step(other, measured)))?;
    let (off, own) = (step(traded, measured), traded.price.value().ln());
    let mut others = candidates
        .iter()
        .filter(|other| other.price != traded.price);
    let is_alone = others.all(|other| off < step(other, own) * MOST_OF_STEP);
    (off <= MOST_APART && is_alone).then_some(at)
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

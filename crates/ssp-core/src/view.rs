pub mod bars;
mod candle_bars;
pub mod matrix;
pub mod series;
pub mod straddle;
pub mod straddle_vwap;
pub mod vwap;
pub mod warmup;
pub mod wave_pricing;

use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::matrix::day::MatrixDay;
use crate::candles::built::Built;
use crate::candles::iv::{CandleIv, SeenIv};
use crate::candles::minutes::CandleMinutes;
use crate::candles::path_source::Walked;
use crate::candles::stock_traded::StockTraded;
use crate::clock::sources::SourceDays;
use crate::registry::key::{Index, Key};
use crate::registry::table::Registry;
use matrix::MatrixSnapshot;
use series::TrackedBars;
use std::sync::Arc;
use straddle_vwap::StraddleOf;
use time::Date;
use vwap::Stamp;
use wave_pricing::DayPricing;

pub trait Holds {
    fn date(&self) -> Date;

    fn chain(&self) -> Option<&DayColumns>;

    fn matrices(&self) -> &[MatrixDay];

    fn is_from_store(&self) -> bool {
        false
    }

    fn candle_iv(&self) -> Option<&CandleIv> {
        None
    }

    fn candle_minutes(&self) -> Option<&CandleMinutes> {
        None
    }

    fn stock_traded(&self) -> Option<&StockTraded> {
        None
    }

    fn walked(&self) -> Option<Walked> {
        None
    }

    fn built(&self) -> Option<&Built> {
        None
    }
}

impl Holds for Arc<DayColumns> {
    fn date(&self) -> Date {
        DayColumns::date(self)
    }

    fn chain(&self) -> Option<&DayColumns> {
        Some(self)
    }

    fn matrices(&self) -> &[MatrixDay] {
        &[]
    }
}

impl Holds for Arc<SourceDays> {
    fn date(&self) -> Date {
        SourceDays::date(self)
    }

    fn chain(&self) -> Option<&DayColumns> {
        SourceDays::chain(self)
    }

    fn matrices(&self) -> &[MatrixDay] {
        SourceDays::matrices(self)
    }

    fn is_from_store(&self) -> bool {
        SourceDays::is_from_store(self)
    }

    fn candle_iv(&self) -> Option<&CandleIv> {
        SourceDays::candle_iv(self)
    }

    fn candle_minutes(&self) -> Option<&CandleMinutes> {
        SourceDays::candle_minutes(self)
    }

    fn stock_traded(&self) -> Option<&StockTraded> {
        SourceDays::stock_traded(self)
    }

    fn walked(&self) -> Option<Walked> {
        SourceDays::walked(self)
    }

    fn built(&self) -> Option<&Built> {
        SourceDays::built(self)
    }
}

#[derive(Debug, Clone)]
pub struct View<'r, D = Arc<DayColumns>> {
    days: D,
    ids: &'r Registry,
    index: Option<Index>,
    now: Option<u64>,
    latest: Option<usize>,
    matrix_latest: Vec<Option<usize>>,
    tracked: Vec<TrackedBars>,
    straddle_vwaps: Vec<(Date, StraddleOf, Vec<Stamp>)>,
    pricing: Option<Arc<DayPricing>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Snapshot<'v> {
    day: &'v DayColumns,
    ids: &'v Registry,
    index: Option<Index>,
    frame: usize,
    now: u64,
    atm_spot: Option<i64>,
}

impl<'r, D: Holds> View<'r, D> {
    pub fn new(days: D, ids: &'r Registry) -> Self {
        let index = days
            .chain()
            .and_then(|day| Index::classified(day.underlying()));
        let matrix_latest = vec![None; days.matrices().len()];
        Self {
            days,
            ids,
            index,
            now: None,
            latest: None,
            matrix_latest,
            tracked: Vec::new(),
            straddle_vwaps: Vec::new(),
            pricing: None,
        }
    }

    pub fn advance(&mut self, second: u64) {
        self.now = Some(second);
        self.latest = self.days.chain().and_then(|day| day.at_or_before(second));
        for (latest, day) in self.matrix_latest.iter_mut().zip(self.days.matrices()) {
            *latest = day.at_or_before(second);
        }
    }

    pub fn share_pricing(&mut self, pricing: Option<Arc<DayPricing>>) {
        self.pricing = pricing;
    }

    pub fn shared_pricing(&self, snapshot: &Snapshot<'_>) -> Option<&DayPricing> {
        self.pricing.as_deref().filter(|day| day.covers(snapshot))
    }

    pub fn now(&self) -> Option<u64> {
        self.now
    }

    pub fn candle_iv(&self) -> Option<SeenIv<'_>> {
        Some(SeenIv::new(self.days.candle_iv()?, self.now?))
    }

    pub fn latest(&self) -> Option<Snapshot<'_>> {
        self.snapshot(self.latest?)
    }

    pub fn at(&self, second: u64) -> Option<Snapshot<'_>> {
        if second > self.now? {
            return None;
        }
        self.snapshot(self.days.chain()?.at_second(second)?)
    }

    pub fn captured(&self) -> impl Iterator<Item = Snapshot<'_>> + '_ {
        let visible = self.latest.map_or(0, |latest| latest + 1);
        (0..visible).filter_map(|frame| self.snapshot(frame))
    }

    pub fn captured_in(
        &self,
        from: u64,
        to: u64,
    ) -> impl DoubleEndedIterator<Item = Snapshot<'_>> + '_ {
        let visible = self.latest.map_or(0, |latest| latest + 1);
        let chain = self.days.chain();
        let first = chain.map_or(0, |day| day.first_from(from));
        let end = chain.map_or(0, |day| day.first_from(to)).min(visible);
        (first..end.max(first)).filter_map(|frame| self.snapshot(frame))
    }

    pub fn has_chain(&self) -> bool {
        self.days.chain().is_some()
    }

    pub fn spot_id(&self) -> Option<u32> {
        self.ids.id(&Key::IndexSpot(self.index?))
    }

    pub fn vix_id(&self) -> Option<u32> {
        self.ids.id(&Key::IndiaVix)
    }

    pub(crate) fn bounds(&self) -> Option<(u64, u64)> {
        let mut bounds = self
            .days
            .chain()
            .filter(|day| !day.is_empty())
            .map(|day| (day.second(0), day.second(day.len() - 1)));
        for day in self.days.matrices().iter().filter(|day| !day.is_empty()) {
            let first = day.second(0);
            let last = day.second(day.len() - 1);
            bounds = Some(bounds.map_or((first, last), |(start, end)| {
                (start.min(first), end.max(last))
            }));
        }
        bounds
    }

    pub fn matrix_latest(&self, kind: MatrixKind) -> Option<MatrixSnapshot<'_>> {
        let (at, day) = self.matrix(kind)?;
        Some(MatrixSnapshot::new(
            day,
            self.ids,
            self.matrix_latest[at]?,
            self.now?,
        ))
    }

    pub fn matrix_at(&self, kind: MatrixKind, second: u64) -> Option<MatrixSnapshot<'_>> {
        let now = self.now?;
        if second > now {
            return None;
        }
        let (_, day) = self.matrix(kind)?;
        Some(MatrixSnapshot::new(
            day,
            self.ids,
            day.at_second(second)?,
            now,
        ))
    }

    fn matrix(&self, kind: MatrixKind) -> Option<(usize, &MatrixDay)> {
        self.days
            .matrices()
            .iter()
            .enumerate()
            .find(|(_, day)| day.kind() == kind)
    }

    fn snapshot(&self, frame: usize) -> Option<Snapshot<'_>> {
        Some(Snapshot {
            day: self.days.chain()?,
            ids: self.ids,
            index: self.index,
            frame,
            now: self.now?,
            atm_spot: None,
        })
    }
}

impl Snapshot<'_> {
    pub fn underlying(&self) -> Underlying {
        self.day.underlying()
    }

    pub fn date(&self) -> Date {
        self.day.date()
    }

    pub fn expiry_date(&self) -> Date {
        self.day.expiry_date()
    }

    pub fn timestamp_ms(&self) -> u64 {
        self.day.timestamp_ms(self.frame)
    }

    pub fn second(&self) -> u64 {
        self.day.second(self.frame)
    }

    pub fn age(&self) -> u64 {
        self.now - self.second()
    }

    pub fn frame(&self) -> usize {
        self.frame
    }

    pub fn columns(&self) -> &DayColumns {
        self.day
    }

    pub fn spot(&self) -> Option<i64> {
        self.day.spot(self.frame)
    }

    pub fn vix(&self) -> Option<i64> {
        self.day.vix(self.frame)
    }

    pub fn strikes(&self) -> &[i64] {
        self.day.strikes(self.frame)
    }

    pub fn position_of(&self, strike_paise: i64) -> Option<usize> {
        self.strikes().binary_search(&strike_paise).ok()
    }

    pub fn atm(&self) -> Option<usize> {
        nearest_strike(self.strikes(), self.atm_spot.or_else(|| self.spot())?)
    }

    pub fn with_atm_spot(self, atm_spot: Option<i64>) -> Self {
        Self { atm_spot, ..self }
    }

    pub fn price(&self, side: Side, field: PriceField, position: usize) -> Option<i64> {
        self.day.price(self.frame, side, field, position)
    }

    pub fn straddle(&self, position: usize) -> Option<i64> {
        straddle::straddle_at(self.day, self.frame, position)
    }

    pub fn cheapest_straddle(&self) -> Option<(usize, i64)> {
        straddle::cheapest_straddle(self.day, self.frame)
    }

    pub fn straddle_by(&self, pick: straddle::StraddlePick) -> Option<i64> {
        straddle::straddle_by(self.day, self.frame, pick)
    }

    pub fn quantity(&self, side: Side, field: QuantityField, position: usize) -> u64 {
        self.day.quantity(self.frame, side, field, position)
    }

    pub fn held_quantity(&self, side: Side, field: QuantityField, position: usize) -> Option<u64> {
        self.day
            .holds(Column::Quantity(field))
            .then(|| self.quantity(side, field, position))
    }

    pub fn security_id(&self, side: Side, position: usize) -> Option<u32> {
        let (expiry, strike_paise) = (self.day.expiry_date(), self.strikes()[position]);
        let key = match self.index {
            Some(index) => Key::IndexOption {
                index,
                expiry,
                strike_paise,
                side,
            },
            None => Key::StockOption {
                symbol: self.day.underlying().name().to_string(),
                expiry,
                strike_paise,
                side,
            },
        };
        self.ids.id(&key)
    }
}

pub fn nearest_strike(strikes: &[i64], spot: i64) -> Option<usize> {
    let above = strikes.partition_point(|strike| *strike < spot);
    let below = above.checked_sub(1);
    match (below, strikes.get(above)) {
        (Some(below), Some(upper)) if upper - spot < spot - strikes[below] => Some(above),
        (Some(below), _) => Some(below),
        (None, Some(_)) => Some(above),
        (None, None) => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/core/view.rs"]
mod tests;

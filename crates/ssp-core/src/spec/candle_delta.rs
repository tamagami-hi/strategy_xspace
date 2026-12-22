use super::expressions::chain_side;
use super::run_market::{RunMarket, position};
use super::strategy::Strategy;
use super::strike::{Selecting, Unresolved};
use crate::archive::chain::columns::Side;
use crate::candles::delta::{CloseDeltas, SeenDelta};
use crate::candles::iv::close_pricing;
use crate::candles::path_day::FrameGrid;
use crate::expr::OptionRef;
use crate::greeks::{FramePricing, Unknown};
use crate::market_table::minutes::Pricing;
use crate::view::wave_pricing::DayPricing;
use crate::view::{Holds, Snapshot, View};
use std::cell::Cell;

pub(super) type CloseMemo = Cell<Option<(u64, Result<FramePricing, Unknown>)>>;

pub(super) fn close_priced(
    snapshot: &Snapshot<'_>,
    (memo, shared): (&CloseMemo, Option<&DayPricing>),
    inputs: Pricing<'_>,
) -> Result<FramePricing, Unknown> {
    let stamp = snapshot.timestamp_ms();
    if let Some((_, priced)) = memo.get().filter(|(at, _)| *at == stamp) {
        return priced;
    }
    let priced = match shared.filter(|day| day.covers(snapshot)) {
        Some(day) => day.close_pricing(snapshot, inputs),
        None => close_pricing(snapshot, inputs),
    };
    memo.set(Some((stamp, priced)));
    priced
}

#[derive(Debug, Clone, Copy)]
pub struct CandleRead<'a> {
    pub grid: FrameGrid,
    pub fyers: Option<SeenDelta<'a>>,
    pub rate_unknown: &'a Cell<bool>,
    pub rate_used: &'a Cell<Option<i64>>,
    pub close: &'a CloseMemo,
    pub shared: Option<&'a DayPricing>,
}

fn known(read: Result<f64, Unknown>, rate_unknown: &Cell<bool>) -> Option<f64> {
    if read == Err(Unknown::NoRiskFreeRate) {
        rate_unknown.set(true);
    }
    read.ok()
}

pub(super) fn candle_deltas(
    snapshot: &Snapshot<'_>,
    side: Side,
    selecting: &Selecting<'_>,
    read: CandleRead<'_>,
) -> Result<Vec<(usize, f64)>, Unresolved> {
    if !read.grid.closes(snapshot.second()) {
        return Err(Unresolved::NoDelta);
    }
    let pricing = Pricing {
        rates: selecting.rates,
        sessions: selecting.sessions,
    };
    let priced = || close_priced(snapshot, (read.close, read.shared), pricing);
    let deltas = CloseDeltas::new(*snapshot, read.fyers, pricing).priced_by(&priced);
    let unrated = Cell::new(false);
    let found: Vec<(usize, f64)> = (0..snapshot.strikes().len())
        .filter_map(|at| Some((at, known(deltas.delta(side, at), &unrated)?.abs())))
        .collect();
    if unrated.get() {
        read.rate_unknown.set(true);
    }
    if let Some(id) = deltas.risk_free_rate() {
        read.rate_used.set(Some(id));
    }
    match (found.is_empty(), unrated.get()) {
        (false, _) => Ok(found),
        (true, true) => Err(Unresolved::NoRiskFreeRate),
        (true, false) => Err(Unresolved::NoDelta),
    }
}

impl Strategy<'_> {
    pub(super) fn candle_read<'s, D: Holds>(&'s self, view: &'s View<D>) -> Option<CandleRead<'s>> {
        let (grid, fyers) = match self.closing_grid() {
            Some(grid) => (grid, None),
            None => (self.candle_frames?, view.candle_delta()),
        };
        Some(CandleRead {
            grid,
            fyers,
            rate_unknown: &self.rate_unknown,
            rate_used: &self.risk_free_rate,
            close: &self.close_pricing,
            shared: view.day_pricing(),
        })
    }
}

impl<D: Holds> RunMarket<'_, '_, '_, D> {
    pub(super) fn candle_delta(&self, option: &OptionRef) -> Option<f64> {
        let second = self.now.second;
        if !self.strategy.at_close(second) {
            return None;
        }
        let snapshot = self.view.at(second)?;
        let at = position(&snapshot, option)?;
        let memo = (
            &self.strategy.close_pricing,
            self.view.shared_pricing(&snapshot),
        );
        let priced = || close_priced(&snapshot, memo, self.inputs());
        let deltas =
            CloseDeltas::new(snapshot, self.view.candle_delta(), self.inputs()).priced_by(&priced);
        let read = deltas.delta(chain_side(option.side), at);
        if let Some(id) = deltas.risk_free_rate() {
            self.strategy.risk_free_rate.set(Some(id));
        }
        known(read, &self.strategy.rate_unknown)
    }
}

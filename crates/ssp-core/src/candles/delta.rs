use crate::archive::chain::columns::Side;
use crate::candles::close_values::CloseValues;
use crate::candles::frame::Cell;
use crate::candles::iv::ClosePriced;
use crate::candles::path_day::FrameGrid;
use crate::candles::read::ChainDay;
use crate::greeks::{FramePricing, PriceBasis, Unknown, frame_pricing_by};
use crate::market_table::minutes::Pricing;
use crate::view::Snapshot;
use std::cell::OnceCell;

const MILLIS: u64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeltaForm {
    Black76,
    Fyers,
}

impl DeltaForm {
    pub fn name(self) -> &'static str {
        match self {
            Self::Black76 => "black76",
            Self::Fyers => "fyers",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Black76, Self::Fyers]
            .into_iter()
            .find(|form| form.name() == name)
    }

    pub fn reads_fyers(self) -> bool {
        self == Self::Fyers
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CandleDelta(CloseValues);

impl CandleDelta {
    pub fn of(day: &ChainDay, grid: FrameGrid) -> Self {
        let close = |frame: usize| {
            let start = day.reading.frames[frame].timestamp_ms;
            grid.stamps(start).last().unwrap_or(start) / MILLIS
        };
        Self(CloseValues::of(day, close, Cell::delta))
    }

    pub fn heap_bytes(&self) -> usize {
        self.0.heap_bytes()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SeenDelta<'a> {
    delta: &'a CandleDelta,
    now: u64,
}

impl<'a> SeenDelta<'a> {
    pub(crate) fn new(delta: &'a CandleDelta, now: u64) -> Self {
        Self { delta, now }
    }

    pub fn at(&self, second: u64, strike_paise: i64, side: Side) -> Option<f64> {
        (second <= self.now)
            .then(|| self.delta.0.at(second, strike_paise, side))
            .flatten()
    }
}

pub struct CloseDeltas<'a> {
    snapshot: Snapshot<'a>,
    fyers: Option<SeenDelta<'a>>,
    pricing: Pricing<'a>,
    priced: OnceCell<Result<FramePricing, Unknown>>,
    pricer: Option<ClosePriced<'a>>,
}

impl<'a> CloseDeltas<'a> {
    pub fn new(snapshot: Snapshot<'a>, fyers: Option<SeenDelta<'a>>, pricing: Pricing<'a>) -> Self {
        Self {
            snapshot,
            fyers,
            pricing,
            priced: OnceCell::new(),
            pricer: None,
        }
    }

    pub fn priced_by(self, pricer: ClosePriced<'a>) -> Self {
        Self {
            pricer: Some(pricer),
            ..self
        }
    }

    pub fn delta(&self, side: Side, position: usize) -> Result<f64, Unknown> {
        let strike = self.snapshot.strikes()[position];
        let second = self.snapshot.second();
        let fyers = self.fyers.and_then(|fyers| fyers.at(second, strike, side));
        if let Some(delta) = fyers {
            return Ok(delta);
        }
        let (rates, sessions) = (self.pricing.rates, self.pricing.sessions);
        let priced = self.priced.get_or_init(|| match self.pricer {
            Some(pricer) => pricer(),
            None => frame_pricing_by(&self.snapshot, rates, sessions, PriceBasis::Close),
        });
        Ok(priced
            .as_ref()
            .map_err(|unknown| *unknown)?
            .greeks(&self.snapshot, side, position)?
            .delta)
    }

    pub fn risk_free_rate(&self) -> Option<i64> {
        let priced = self.priced.get()?.as_ref().ok()?;
        Some(priced.risk_free_rate_id)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/delta.rs"]
mod tests;

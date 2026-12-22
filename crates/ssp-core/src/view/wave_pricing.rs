use crate::archive::chain::columns::Side;
use crate::archive::chain::day::DayColumns;
use crate::clock::sources::SourceDays;
use crate::greeks::{FramePricing, Greeks, PriceBasis, Unknown, frame_pricing, frame_pricing_by};
use crate::market_table::minutes::Pricing;
use crate::view::Snapshot;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

type Priced = Result<FramePricing, Unknown>;
type Greeked = Result<Greeks, Unknown>;

#[derive(Debug, Default)]
pub struct WavePricing {
    day: Mutex<Option<Arc<DayPricing>>>,
}

#[derive(Debug)]
pub struct DayPricing {
    day: Arc<SourceDays>,
    frames: Vec<FrameMemo>,
}

#[derive(Debug, Default)]
struct FrameMemo {
    mid: OnceLock<Priced>,
    close: OnceLock<Priced>,
    greeks: Mutex<Vec<(Side, usize, Greeked)>>,
}

#[derive(Debug)]
pub struct PricedDay<'w> {
    wave: &'w WavePricing,
}

impl Drop for PricedDay<'_> {
    fn drop(&mut self) {
        *self.wave.held() = None;
    }
}

impl WavePricing {
    pub fn begin(&self, day: &Arc<SourceDays>) -> PricedDay<'_> {
        let frames = day.chain().map_or(0, DayColumns::len);
        let priced = DayPricing {
            day: Arc::clone(day),
            frames: (0..frames).map(|_| FrameMemo::default()).collect(),
        };
        *self.held() = Some(Arc::new(priced));
        PricedDay { wave: self }
    }

    pub fn current(&self) -> Option<Arc<DayPricing>> {
        self.held().clone()
    }

    fn held(&self) -> MutexGuard<'_, Option<Arc<DayPricing>>> {
        self.day.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl DayPricing {
    pub fn covers(&self, snapshot: &Snapshot<'_>) -> bool {
        let chain = self.day.chain();
        chain.is_some_and(|chain| std::ptr::eq(chain, snapshot.columns()))
    }

    pub fn pricing(&self, snapshot: &Snapshot<'_>, inputs: Pricing<'_>) -> Priced {
        match self.memo(snapshot, inputs) {
            Some((_, priced)) => priced,
            None => frame_pricing(snapshot, inputs.rates, inputs.sessions),
        }
    }

    pub fn close_pricing(&self, snapshot: &Snapshot<'_>, inputs: Pricing<'_>) -> Priced {
        let (rates, sessions) = (inputs.rates, inputs.sessions);
        let priced = || frame_pricing_by(snapshot, rates, sessions, PriceBasis::Close);
        match self.frames.get(snapshot.frame()) {
            Some(memo) => *memo.close.get_or_init(priced),
            None => priced(),
        }
    }

    pub fn greeks(
        &self,
        snapshot: &Snapshot<'_>,
        side: Side,
        position: usize,
        inputs: Pricing<'_>,
    ) -> Greeked {
        let Some((memo, pricing)) = self.memo(snapshot, inputs) else {
            let pricing = frame_pricing(snapshot, inputs.rates, inputs.sessions)?;
            return pricing.greeks(snapshot, side, position);
        };
        let pricing = pricing?;
        let mut held = memo.greeks.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = held
            .iter()
            .find(|(at, place, _)| *at == side && *place == position);
        if let Some((_, _, greeks)) = kept {
            return *greeks;
        }
        let greeks = pricing.greeks(snapshot, side, position);
        held.push((side, position, greeks));
        greeks
    }

    fn memo(&self, snapshot: &Snapshot<'_>, inputs: Pricing<'_>) -> Option<(&FrameMemo, Priced)> {
        let slot = self.frames.get(snapshot.frame())?;
        let (rates, sessions) = (inputs.rates, inputs.sessions);
        let priced = *slot
            .mid
            .get_or_init(|| frame_pricing(snapshot, rates, sessions));
        Some((slot, priced))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/wave_pricing.rs"]
mod tests;

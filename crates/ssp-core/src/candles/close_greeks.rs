use crate::archive::chain::columns::Side;
use crate::candles::frame::Cell;
use crate::clock::sources::SourceDays;
use crate::greeks::{FramePricing, Greeks, PriceBasis, Unknown, frame_pricing_by};
use crate::market_table::minutes::Pricing;
use crate::view::View;
use std::sync::Arc;

const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SideGreeks {
    pub iv: Option<f64>,
    pub delta: Option<f64>,
    pub iv_computed: bool,
    pub delta_computed: bool,
    pub missing: Option<Unknown>,
}

pub fn side_greeks(cell: Cell, computed: impl FnOnce() -> Result<Greeks, Unknown>) -> SideGreeks {
    let fyers = SideGreeks {
        iv: cell.iv().map(|iv| iv / PERCENT),
        delta: cell.delta(),
        ..SideGreeks::default()
    };
    if !cell.exists() || (fyers.iv.is_some() && fyers.delta.is_some()) {
        return fyers;
    }
    match computed() {
        Ok(greeks) => SideGreeks {
            iv: fyers.iv.or(Some(greeks.iv)),
            delta: fyers.delta.or(Some(greeks.delta)),
            iv_computed: fyers.iv.is_none(),
            delta_computed: fyers.delta.is_none(),
            missing: None,
        },
        Err(unknown) => SideGreeks {
            missing: Some(unknown),
            ..fyers
        },
    }
}

pub struct CloseGreeks {
    view: View<Arc<SourceDays>>,
    pricing: Result<FramePricing, Unknown>,
}

impl CloseGreeks {
    pub fn at(days: Arc<SourceDays>, second: u64, pricing: Pricing<'_>) -> Self {
        let mut view = View::new(days);
        view.advance(second);
        let (rates, sessions) = (pricing.rates, pricing.sessions);
        let priced = view
            .latest()
            .ok_or(Unknown::NoQuote)
            .and_then(|snapshot| frame_pricing_by(&snapshot, rates, sessions, PriceBasis::Close));
        Self {
            view,
            pricing: priced,
        }
    }

    pub fn greeks(&self, side: Side, position: usize) -> Result<Greeks, Unknown> {
        let pricing = self.pricing?;
        let snapshot = self.view.latest().ok_or(Unknown::NoQuote)?;
        pricing.greeks(&snapshot, side, position)
    }
}

pub struct CandleGreeks {
    close: CloseGreeks,
}

impl CandleGreeks {
    pub fn at(days: Arc<SourceDays>, second: u64, pricing: Pricing<'_>) -> Self {
        let close = CloseGreeks::at(days, second, pricing);
        Self { close }
    }

    pub fn side(&self, cell: Cell, side: Side, position: usize) -> SideGreeks {
        side_greeks(cell, || self.close.greeks(side, position))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/close_greeks.rs"]
mod tests;

use crate::archive::chain::columns::Side;
use crate::candles::frame::Cell;
use crate::clock::sources::SourceDays;
use crate::greeks::{FramePricing, Greeks, PriceBasis, Unknown, frame_pricing_by};
use crate::market_table::minutes::Pricing;
use crate::view::{Snapshot, View};
use std::sync::Arc;

const PERCENT: f64 = 100.0;
const PAISE: f64 = 100.0;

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnGreeks {
    pub greeks: Greeks,
    pub other_side: bool,
}

pub fn own_greeks(
    pricing: &FramePricing,
    chain: &Snapshot<'_>,
    side: Side,
    position: usize,
) -> Result<OwnGreeks, Unknown> {
    let why = match pricing.greeks(chain, side, position) {
        Ok(greeks) => {
            return Ok(OwnGreeks {
                greeks,
                other_side: false,
            });
        }
        Err(why) => why,
    };
    let holds_no_volatility = matches!(
        why,
        Unknown::UnderIntrinsic | Unknown::OverUpperBound | Unknown::Solver
    );
    if !holds_no_volatility {
        return Err(why);
    }
    let strike = chain.strikes()[position] as f64 / PAISE;
    let other = pricing.greeks(chain, side.other(), position);
    let greeks = other.and_then(|other| pricing.at_iv(side, strike, other.iv));
    greeks.map_err(|_| why).map(|greeks| OwnGreeks {
        greeks,
        other_side: true,
    })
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

    pub fn own(&self, side: Side, position: usize) -> Result<OwnGreeks, Unknown> {
        let pricing = self.pricing?;
        let snapshot = self.view.latest().ok_or(Unknown::NoQuote)?;
        own_greeks(&pricing, &snapshot, side, position)
    }

    pub fn pricing(&self) -> Result<FramePricing, Unknown> {
        self.pricing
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
#[path = "../../../../tests/unit/core/candles/own_greeks.rs"]
mod own_tests;
#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/close_greeks.rs"]
mod tests;

mod averages;
mod chain;
mod lookback;
mod oscillators;
mod profile;
mod ranges;
mod spike;
mod trend;
mod window;

use crate::expr::market::Bar;

pub(crate) use averages::{Deviation, Seeded, Sma, Wma};
pub(crate) use chain::{
    PcrScope, PivotKind, PivotLevel, atm_iv, iv_rank, oi_change, pivot, put_call_ratio,
};
pub(crate) use lookback::{Ago, Extreme, LastWhen, Lookback, Memory, Reach};
pub(crate) use oscillators::{BandPart, Bollinger, Macd, MacdPart, Rsi};
pub(crate) use profile::move_between;
pub(crate) use ranges::{Donchian, OpeningRange, RangePart, RealisedVol, Stoch, StochPart};
pub(crate) use spike::{Spike, SpikePart, SpikeRule};
pub(crate) use trend::{Adx, AdxPart, Atr, Supertrend, SupertrendPart};

#[derive(Debug, Clone)]
pub(crate) enum Indicator {
    Sma(Sma),
    Ema(Seeded),
    Wma(Wma),
    Rsi(Rsi),
    Macd(Macd),
    Bollinger(Bollinger),
    Deviation(Deviation),
}

impl Indicator {
    pub(crate) fn push(&mut self, sample: Option<f64>) -> Option<f64> {
        match self {
            Self::Sma(state) => state.push(sample),
            Self::Ema(state) => state.push(sample),
            Self::Wma(state) => state.push(sample),
            Self::Rsi(state) => state.push(sample),
            Self::Macd(state) => state.push(sample),
            Self::Bollinger(state) => state.push(sample),
            Self::Deviation(state) => state.push(sample),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum BarIndicator {
    Atr(Atr),
    Supertrend(Supertrend),
    Adx(Adx),
    Stoch(Stoch),
    Donchian(Donchian),
}

impl BarIndicator {
    pub(crate) fn push(&mut self, bar: &Bar) -> Option<f64> {
        match self {
            Self::Atr(state) => state.push(bar),
            Self::Supertrend(state) => state.push(bar),
            Self::Adx(state) => state.push(bar),
            Self::Stoch(state) => state.push(bar),
            Self::Donchian(state) => state.push(bar),
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/indicators/oracle.rs"]
mod oracle_tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/indicators/worked.rs"]
mod worked_tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/indicators/chain.rs"]
mod chain_tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/indicators/gaps.rs"]
mod gap_tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/indicators/lookback.rs"]
mod lookback_tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/indicators/memory.rs"]
mod memory_tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/indicators/deviation.rs"]
mod deviation_tests;

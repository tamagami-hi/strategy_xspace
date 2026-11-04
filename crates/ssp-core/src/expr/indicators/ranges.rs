use super::averages::Sma;
use super::oscillators::BandPart;
use super::window::Window;
use crate::expr::market::Bar;

const FULL_SCALE: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StochPart {
    K,
    D,
}

#[derive(Debug, Clone)]
pub(crate) struct Stoch {
    highs: Window,
    lows: Window,
    k: Sma,
    d: Sma,
    seen: usize,
    known_from: usize,
    part: StochPart,
}

impl Stoch {
    pub(crate) fn new(k_period: usize, k_smooth: usize, d_period: usize, part: StochPart) -> Self {
        Self {
            highs: Window::new(k_period),
            lows: Window::new(k_period),
            k: Sma::new(k_smooth),
            d: Sma::new(d_period),
            seen: 0,
            known_from: k_period + k_smooth + d_period - 2,
            part,
        }
    }

    fn raw(&self, close: f64) -> Option<f64> {
        let highest = self.highs.highest()?;
        let lowest = self.lows.lowest()?;
        (highest > lowest).then(|| FULL_SCALE * (close - lowest) / (highest - lowest))
    }

    pub(crate) fn push(&mut self, bar: &Bar) -> Option<f64> {
        self.highs.push(Some(bar.high as f64));
        self.lows.push(Some(bar.low as f64));
        let raw = self.raw(bar.close as f64);
        let k = self.k.push(raw);
        let d = self.d.push(k);
        self.seen += 1;
        if self.seen < self.known_from {
            return None;
        }
        match self.part {
            StochPart::K => k,
            StochPart::D => d,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Donchian {
    highs: Window,
    lows: Window,
    part: BandPart,
}

impl Donchian {
    pub(crate) fn new(period: usize, part: BandPart) -> Self {
        Self {
            highs: Window::new(period),
            lows: Window::new(period),
            part,
        }
    }

    pub(crate) fn push(&mut self, bar: &Bar) -> Option<f64> {
        self.highs.push(Some(bar.high as f64));
        self.lows.push(Some(bar.low as f64));
        let upper = self.highs.highest()?;
        let lower = self.lows.lowest()?;
        Some(match self.part {
            BandPart::Upper => upper,
            BandPart::Lower => lower,
            BandPart::Mid => (upper + lower) / 2.0,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Vwap {
    priced: f64,
    volume: f64,
    is_broken: bool,
}

impl Vwap {
    pub(crate) fn push(&mut self, bar: &Bar) -> Option<f64> {
        if bar.volume.is_none() {
            self.is_broken = true;
        }
        let volume = bar.volume.filter(|_| !self.is_broken)? as f64;
        let typical = (bar.high as f64 + bar.low as f64 + bar.close as f64) / 3.0;
        self.priced += typical * volume;
        self.volume += volume;
        (self.volume > 0.0).then(|| self.priced / self.volume)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RangePart {
    High,
    Low,
}

#[derive(Debug, Clone)]
pub(crate) struct OpeningRange {
    start: u32,
    end: u32,
    high: Option<f64>,
    low: Option<f64>,
    part: RangePart,
}

impl OpeningRange {
    pub(crate) fn new(start: u32, end: u32, part: RangePart) -> Self {
        Self {
            start,
            end,
            high: None,
            low: None,
            part,
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>, time: u32) -> Option<f64> {
        if time >= self.end {
            return match self.part {
                RangePart::High => self.high,
                RangePart::Low => self.low,
            };
        }
        if let Some(sample) = sample.filter(|_| time >= self.start) {
            self.high = Some(self.high.map_or(sample, |high| high.max(sample)));
            self.low = Some(self.low.map_or(sample, |low| low.min(sample)));
        }
        None
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RealisedVol {
    period: usize,
    every: u64,
    last: Option<(u64, f64)>,
    returns: Window,
    deviation: Option<f64>,
}

impl RealisedVol {
    pub(crate) fn new(period: usize, every: u32) -> Self {
        Self {
            period,
            every: u64::from(every),
            last: None,
            returns: Window::new(period),
            deviation: None,
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>, second: u64) -> Option<f64> {
        let sample = sample?;
        let Some((at, before)) = self.last else {
            self.last = Some((second, sample));
            return self.deviation;
        };
        if second >= at + self.every {
            let is_one_step = second < at + 2 * self.every;
            let is_positive = sample > 0.0 && before > 0.0;
            self.returns
                .push((is_one_step && is_positive).then(|| (sample / before).ln()));
            self.last = Some((second, sample));
            self.deviation = self.returns.deviation((self.period - 1) as f64);
        }
        self.deviation
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/realised_vol.rs"]
mod realised_vol_tests;

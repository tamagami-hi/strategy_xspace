use crate::clock::unix_second;
use std::num::NonZeroU16;
use time::macros::time;
use time::{Date, Time};

pub const BAR_ORIGIN: Time = time!(09:15);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Timeframe {
    Minutes(NonZeroU16),
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub second: u64,
    pub ltp: Option<i64>,
    pub volume: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub start: u64,
    pub end: u64,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: Option<u64>,
    pub gapped: u32,
    pub partial: bool,
}

struct Window {
    index: u64,
    start: u64,
    end: u64,
    partial: bool,
}

struct Prices {
    open: i64,
    high: i64,
    low: i64,
    close: i64,
    seconds: u64,
    last_second: u64,
}

impl Prices {
    fn new(second: u64, ltp: i64) -> Self {
        Self {
            open: ltp,
            high: ltp,
            low: ltp,
            close: ltp,
            seconds: 1,
            last_second: second,
        }
    }

    fn add(&mut self, second: u64, ltp: i64) {
        self.high = self.high.max(ltp);
        self.low = self.low.min(ltp);
        self.close = ltp;
        if second > self.last_second {
            self.seconds += 1;
            self.last_second = second;
        }
    }
}

struct Forming {
    window: Window,
    prices: Option<Prices>,
    base_volume: Option<u64>,
    last_volume: Option<u64>,
    last_known_volume: Option<u64>,
    volume_fell: bool,
}

impl Forming {
    fn new(window: Window, base_volume: Option<u64>) -> Self {
        Self {
            window,
            prices: None,
            base_volume,
            last_volume: None,
            last_known_volume: base_volume,
            volume_fell: false,
        }
    }

    fn add(&mut self, sample: Sample) {
        self.last_volume = sample.volume;
        if let Some(volume) = sample.volume {
            self.volume_fell |= self.last_known_volume.is_some_and(|last| volume < last);
            self.last_known_volume = Some(volume);
        }
        if let Some(ltp) = sample.ltp {
            match self.prices.as_mut() {
                Some(prices) => prices.add(sample.second, ltp),
                None => self.prices = Some(Prices::new(sample.second, ltp)),
            }
        }
    }

    fn finish(self) -> Option<Bar> {
        let prices = self.prices?;
        let window = self.window;
        let length = window.end - window.start;
        Some(Bar {
            start: window.start,
            end: window.end,
            open: prices.open,
            high: prices.high,
            low: prices.low,
            close: prices.close,
            volume: self
                .last_volume
                .zip(self.base_volume)
                .filter(|_| !self.volume_fell)
                .and_then(|(last, base)| last.checked_sub(base)),
            gapped: u32::try_from(length.saturating_sub(prices.seconds)).unwrap_or(u32::MAX),
            partial: window.partial,
        })
    }
}

pub fn day_bars(
    date: Date,
    timeframe: Timeframe,
    close: u64,
    samples: impl IntoIterator<Item = Sample>,
) -> Vec<Bar> {
    let origin = unix_second(date, BAR_ORIGIN);
    let mut bars = Vec::new();
    if close <= origin {
        return bars;
    }
    let width = match timeframe {
        Timeframe::Minutes(minutes) => u64::from(minutes.get()) * 60,
        Timeframe::Session => close - origin,
    };
    let mut base_volume = None;
    let mut forming: Option<Forming> = None;
    for sample in samples {
        if sample.second <= origin {
            base_volume = sample.volume;
            continue;
        }
        if sample.second > close {
            break;
        }
        let index = (sample.second - origin - 1) / width;
        match forming.as_mut() {
            Some(bar) if bar.window.index == index => bar.add(sample),
            _ => {
                if let Some(done) = forming.take() {
                    base_volume = done.last_volume;
                    bars.extend(done.finish());
                }
                let start = origin + index * width;
                let window = Window {
                    index,
                    start,
                    end: (start + width).min(close),
                    partial: start + width > close,
                };
                let mut bar = Forming::new(window, base_volume);
                bar.add(sample);
                forming = Some(bar);
            }
        }
    }
    bars.extend(forming.and_then(Forming::finish));
    bars
}

pub fn closed_by(bars: &[Bar], second: u64) -> &[Bar] {
    &bars[..bars.partition_point(|bar| bar.end <= second)]
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/bars.rs"]
mod tests;

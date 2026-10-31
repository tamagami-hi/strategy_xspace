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

struct Forming {
    window: Window,
    open: i64,
    high: i64,
    low: i64,
    close: i64,
    seconds: u64,
    last_second: u64,
    base_volume: Option<u64>,
    last_volume: Option<u64>,
}

impl Forming {
    fn new(window: Window, sample: Sample, ltp: i64, base_volume: Option<u64>) -> Self {
        Self {
            window,
            open: ltp,
            high: ltp,
            low: ltp,
            close: ltp,
            seconds: 1,
            last_second: sample.second,
            base_volume,
            last_volume: sample.volume,
        }
    }

    fn add(&mut self, sample: Sample, ltp: i64) {
        self.high = self.high.max(ltp);
        self.low = self.low.min(ltp);
        self.close = ltp;
        self.last_volume = sample.volume;
        if sample.second > self.last_second {
            self.seconds += 1;
            self.last_second = sample.second;
        }
    }

    fn finish(self) -> Bar {
        let window = self.window;
        let length = window.end - window.start;
        Bar {
            start: window.start,
            end: window.end,
            open: self.open,
            high: self.high,
            low: self.low,
            close: self.close,
            volume: self
                .last_volume
                .zip(self.base_volume)
                .and_then(|(last, base)| last.checked_sub(base)),
            gapped: u32::try_from(length.saturating_sub(self.seconds)).unwrap_or(u32::MAX),
            partial: window.partial,
        }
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
        let Some(ltp) = sample.ltp else {
            continue;
        };
        if sample.second < origin {
            base_volume = sample.volume;
            continue;
        }
        if sample.second >= close {
            break;
        }
        let index = (sample.second - origin) / width;
        match forming.as_mut() {
            Some(bar) if bar.window.index == index => bar.add(sample, ltp),
            _ => {
                if let Some(done) = forming.take() {
                    base_volume = done.last_volume;
                    bars.push(done.finish());
                }
                let start = origin + index * width;
                let window = Window {
                    index,
                    start,
                    end: (start + width).min(close),
                    partial: start + width > close,
                };
                forming = Some(Forming::new(window, sample, ltp, base_volume));
            }
        }
    }
    bars.extend(forming.map(Forming::finish));
    bars
}

pub fn closed_by(bars: &[Bar], second: u64) -> &[Bar] {
    &bars[..bars.partition_point(|bar| bar.end <= second)]
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/bars.rs"]
mod tests;

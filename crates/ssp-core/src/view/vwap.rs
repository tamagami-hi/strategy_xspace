use crate::view::bars::Sample;
use std::collections::HashMap;
use std::hash::Hash;

pub const MINUTE: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Legs<K> {
    One(K),
    Pair(K, K),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stamp {
    pub end: u64,
    pub vwap: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub end: u64,
    pub price: Option<i64>,
    pub weight: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct Running {
    weighted: f64,
    weight: f64,
    has_baseline: bool,
}

impl Running {
    fn add(&mut self, price: i64, weight: u64) {
        if self.has_baseline && weight > 0 {
            self.weighted += price as f64 * weight as f64;
            self.weight += weight as f64;
        }
        self.has_baseline = true;
    }

    fn vwap(&self) -> Option<f64> {
        (self.weight > 0.0).then(|| self.weighted / self.weight)
    }
}

#[derive(Debug, Clone, Copy)]
struct Forming<K> {
    start: u64,
    price: i64,
    legs: Legs<K>,
}

#[derive(Debug, Clone)]
pub struct MinuteVwap<K> {
    open: u64,
    forming: Option<Forming<K>>,
    latest: HashMap<K, u64>,
    marks: HashMap<K, u64>,
    running: Running,
}

pub fn minute_of(second: u64) -> u64 {
    second - second % MINUTE
}

impl<K: Eq + Hash + Copy> MinuteVwap<K> {
    pub fn from(open: u64) -> Self {
        Self {
            open,
            forming: None,
            latest: HashMap::new(),
            marks: HashMap::new(),
            running: Running::default(),
        }
    }

    pub fn reach(&mut self, second: u64) -> Option<Stamp> {
        let done = self
            .forming
            .filter(|forming| minute_of(second) > forming.start)?;
        self.forming = None;
        let weight = self.weight_of(done.legs);
        self.running.add(done.price, weight);
        self.marks.clone_from(&self.latest);
        Some(Stamp {
            end: done.start + MINUTE,
            vwap: self.stamp(),
        })
    }

    fn traded(&self, key: K) -> u64 {
        match (self.latest.get(&key), self.marks.get(&key)) {
            (Some(now), Some(before)) => now.saturating_sub(*before),
            _ => 0,
        }
    }

    fn weight_of(&self, legs: Legs<K>) -> u64 {
        match legs {
            Legs::One(key) => self.traded(key),
            Legs::Pair(call, put) => self.traded(call).min(self.traded(put)),
        }
    }

    pub fn volume(&mut self, second: u64, key: K, volume: u64) {
        if second < self.open {
            return;
        }
        self.reach(second);
        self.latest.insert(key, volume);
    }

    pub fn price(&mut self, second: u64, price: i64, legs: Legs<K>) {
        if second < self.open {
            return;
        }
        self.reach(second);
        self.forming = Some(Forming {
            start: minute_of(second),
            price,
            legs,
        });
    }

    pub fn stamp(&self) -> Option<f64> {
        self.running.vwap()
    }
}

pub fn minute_stamps(open: u64, samples: &[Sample]) -> Vec<Stamp> {
    let mut vwap = MinuteVwap::from(open);
    let mut stamps = Vec::new();
    for sample in samples {
        stamps.extend(vwap.reach(sample.second));
        if let Some(volume) = sample.volume {
            vwap.volume(sample.second, (), volume);
        }
        if let Some(ltp) = sample.ltp {
            vwap.price(sample.second, ltp, Legs::One(()));
        }
    }
    stamps.extend(vwap.reach(u64::MAX));
    stamps
}

pub fn closing_minute_stamps(open: u64, samples: &[Sample]) -> Vec<Stamp> {
    let closing: Vec<Sample> = samples
        .iter()
        .map(|sample| Sample {
            second: sample.second.saturating_sub(1),
            ..*sample
        })
        .collect();
    minute_stamps(open, &closing)
}

pub fn bar_stamps(bars: impl IntoIterator<Item = Bar>) -> Vec<Stamp> {
    let mut running = Running::default();
    bars.into_iter()
        .map(|bar| {
            if let Some(price) = bar.price {
                running.add(price, bar.weight);
            }
            Stamp {
                end: bar.end,
                vwap: running.vwap(),
            }
        })
        .collect()
}

pub fn stamp_by(stamps: &[Stamp], second: u64) -> Option<f64> {
    let reached = stamps.partition_point(|stamp| stamp.end <= second);
    stamps[..reached].last()?.vwap
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/vwap.rs"]
mod tests;

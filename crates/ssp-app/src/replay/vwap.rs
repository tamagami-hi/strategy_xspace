use crate::replay::grid::MILLIS;
use crate::replay::series::{Refused, atm_at, held_strike};
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{PriceField, QuantityField, Side};
use ssp_core::archive::chain::day::DayColumns;
use std::collections::{BTreeMap, BTreeSet};

pub const WIDTHS: [u64; 7] = [1, 5, 15, 60, 180, 300, 900];
const QUARTER_MS: u64 = 900_000;
const TYPICAL_PARTS: f64 = 3.0;
const NEEDS_A_WIDTH: Refused = (
    "width_seconds",
    "the chart's candle width: 1, 5, 15, 60, 180, 300 or 900",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VwapOf {
    Straddle { strike: i64 },
    AtmStraddle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VwapAsked {
    pub of: VwapOf,
    pub width: u64,
}

pub fn origin_of(first_ts: u64) -> u64 {
    first_ts / QUARTER_MS * QUARTER_MS
}

pub fn vwap_asked(
    day: &DayColumns,
    of: &str,
    strike: Option<i64>,
    width: Option<u64>,
) -> Option<Result<VwapAsked, Refused>> {
    let of = match of {
        "straddle_vwap" => held_strike(day, strike).map(|strike| VwapOf::Straddle { strike }),
        "atm_straddle_vwap" => Ok(VwapOf::AtmStraddle),
        _ => return None,
    };
    let width = width.filter(|width| WIDTHS.contains(width));
    Some(of.and_then(|of| {
        let width = width.ok_or(NEEDS_A_WIDTH)?;
        Ok(VwapAsked { of, width })
    }))
}

#[derive(Debug, Clone, Copy)]
struct Candles {
    origin: u64,
    width: u64,
}

impl Candles {
    fn start(self, ts: u64) -> u64 {
        if self.width == 1 {
            return ts;
        }
        let span = self.width * MILLIS;
        self.origin + (ts - MILLIS - self.origin) / span * span
    }

    fn end(self, start: u64) -> u64 {
        if self.width == 1 {
            start
        } else {
            start + self.width * MILLIS
        }
    }

    fn priced(self, ts: u64) -> bool {
        self.width == 1 || ts > self.origin
    }
}

#[derive(Debug, Clone, Copy)]
struct Bucket {
    start: u64,
    base: Option<u64>,
    last: u64,
    fell: bool,
}

impl Bucket {
    fn opened(start: u64, base: Option<u64>, volume: u64) -> Self {
        let fell = base.is_some_and(|base| volume < base);
        Self {
            start,
            base,
            last: volume,
            fell,
        }
    }

    fn grown(self, volume: u64) -> Self {
        Self {
            last: volume,
            fell: self.fell || volume < self.last,
            ..self
        }
    }

    fn volume(self) -> Option<u64> {
        if self.fell {
            return None;
        }
        self.last.checked_sub(self.base?)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Volumes {
    base: Option<u64>,
    forming: Option<Bucket>,
}

impl Volumes {
    fn read(self, candles: Candles, ts: u64, volume: u64) -> (Self, Option<Bucket>) {
        if ts <= candles.origin {
            let base = Some(volume);
            return (Self { base, ..self }, None);
        }
        let start = candles.start(ts);
        match self.forming {
            Some(bucket) if bucket.start == start => {
                let forming = Some(bucket.grown(volume));
                (Self { forming, ..self }, None)
            }
            closed => {
                let base = closed.map_or(self.base, |bucket| Some(bucket.last));
                let forming = Some(Bucket::opened(start, base, volume));
                (Self { base, forming }, closed)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Candle {
    start: u64,
    high: i64,
    low: i64,
    close: i64,
    closed_volume: Option<Option<u64>>,
}

impl Candle {
    fn opened(start: u64, price: i64) -> Self {
        Self {
            start,
            high: price,
            low: price,
            close: price,
            closed_volume: None,
        }
    }

    fn grown(self, price: i64) -> Self {
        Self {
            high: self.high.max(price),
            low: self.low.min(price),
            close: price,
            ..self
        }
    }

    fn typical(self) -> f64 {
        (self.high + self.low + self.close) as f64 / TYPICAL_PARTS
    }
}

#[derive(Debug, Clone, Copy)]
struct Sample {
    typical: f64,
    volume: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Weighed {
    weighted: f64,
    traded: u64,
    lost: bool,
}

impl Weighed {
    fn step(self, sample: Option<Sample>) -> (Self, Option<f64>) {
        let Some(sample) = sample else {
            return (self, None);
        };
        let volume = sample.volume.filter(|_| !self.lost);
        let Some(volume) = volume else {
            return (Self { lost: true, ..self }, None);
        };
        let weighed = Self {
            weighted: self.weighted + sample.typical * volume as f64,
            traded: self.traded + volume,
            lost: false,
        };
        let value = (weighed.traded > 0).then(|| weighed.weighted / weighed.traded as f64);
        (weighed, value)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Leg {
    volumes: Volumes,
    candle: Option<Candle>,
    settled: Weighed,
}

impl Leg {
    fn read(self, candles: Candles, ts: u64, reading: Reading) -> Self {
        let Reading { price, volume } = reading;
        let counted = volume.map_or(self, |volume| self.counted(candles, ts, volume));
        let price = price.filter(|_| candles.priced(ts));
        price.map_or(counted, |price| counted.priced(candles, ts, price))
    }

    fn counted(self, candles: Candles, ts: u64, volume: u64) -> Self {
        let (volumes, closed) = self.volumes.read(candles, ts, volume);
        let candle = match (self.candle, closed) {
            (Some(candle), Some(closed)) if candle.start == closed.start => Some(Candle {
                closed_volume: Some(closed.volume()),
                ..candle
            }),
            (candle, _) => candle,
        };
        Self {
            volumes,
            candle,
            ..self
        }
    }

    fn priced(self, candles: Candles, ts: u64, price: i64) -> Self {
        let start = candles.start(ts);
        match self.candle {
            Some(candle) if candle.start == start => Self {
                candle: Some(candle.grown(price)),
                ..self
            },
            before => Self {
                settled: before.map_or(self.settled, |candle| self.stepped(candles, candle).0),
                candle: Some(Candle::opened(start, price)),
                ..self
            },
        }
    }

    fn stepped(self, candles: Candles, candle: Candle) -> (Weighed, Option<f64>) {
        let counts = candles.end(candle.start) > candles.origin;
        let sample = counts.then(|| Sample {
            typical: candle.typical(),
            volume: self.volume_of(candle),
        });
        self.settled.step(sample)
    }

    fn volume_of(self, candle: Candle) -> Option<u64> {
        match self.volumes.forming {
            Some(bucket) if bucket.start == candle.start => bucket.volume(),
            _ => candle.closed_volume.flatten(),
        }
    }

    fn vwap(self, candles: Candles) -> Option<f64> {
        self.stepped(candles, self.candle?).1
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Reading {
    price: Option<i64>,
    volume: Option<u64>,
}

impl Reading {
    fn then(self, later: Self) -> Self {
        Self {
            price: later.price,
            volume: later.volume.or(self.volume),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Track {
    settled: Leg,
    second: Reading,
    now: Leg,
}

impl Track {
    fn read(self, candles: Candles, ts: u64, fresh: bool, reading: Reading) -> Self {
        let (settled, second) = if fresh {
            (self.now, reading)
        } else {
            (self.settled, self.second.then(reading))
        };
        let now = settled.read(candles, ts, second);
        Self {
            settled,
            second,
            now,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Straddle {
    call: Track,
    put: Track,
}

impl Straddle {
    fn read(self, day: &DayColumns, frame: usize, strike: i64, candles: Candles) -> Self {
        let ts = day.second(frame) * MILLIS;
        let fresh = frame == 0 || day.second(frame - 1) != day.second(frame);
        let position = day.strikes(frame).binary_search(&strike).ok();
        let reading = |side: Side| Reading {
            price: position.and_then(|at| day.price(frame, side, PriceField::Ltp, at)),
            volume: position.map(|at| day.quantity(frame, side, QuantityField::Volume, at)),
        };
        Self {
            call: self.call.read(candles, ts, fresh, reading(Side::Call)),
            put: self.put.read(candles, ts, fresh, reading(Side::Put)),
        }
    }

    fn vwap(self, candles: Candles) -> Option<f64> {
        Some(self.call.now.vwap(candles)? + self.put.now.vwap(candles)?)
    }
}

fn straddle_values(day: &DayColumns, candles: Candles, strike: i64) -> Vec<Option<f64>> {
    let frames = 0..day.len();
    let walked = frames.scan(Straddle::default(), |straddle, frame| {
        *straddle = straddle.read(day, frame, strike, candles);
        Some(straddle.vwap(candles))
    });
    walked.collect()
}

fn atm_values(day: &DayColumns, candles: Candles) -> Vec<Option<f64>> {
    let atm: Vec<Option<i64>> = (0..day.len()).map(|frame| atm_at(day, frame)).collect();
    let strikes: BTreeSet<i64> = atm.iter().flatten().copied().collect();
    let mut held: BTreeMap<i64, Straddle> = strikes
        .into_iter()
        .map(|strike| (strike, Straddle::default()))
        .collect();
    atm.iter()
        .enumerate()
        .map(|(frame, strike)| {
            for (each, straddle) in held.iter_mut() {
                *straddle = straddle.read(day, frame, *each, candles);
            }
            strike.and_then(|strike| held.get(&strike)?.vwap(candles))
        })
        .collect()
}

pub fn vwap_view(day: &DayColumns, asked: VwapAsked, origin: u64) -> Value {
    if day.is_empty() {
        return json!({ "from_ts": null, "after": [], "value": [] });
    }
    let candles = Candles {
        origin,
        width: asked.width,
    };
    let first = day.second(0);
    let after: Vec<u64> = (0..day.len())
        .map(|frame| day.second(frame) - first)
        .collect();
    let value = match asked.of {
        VwapOf::Straddle { strike } => straddle_values(day, candles, strike),
        VwapOf::AtmStraddle => atm_values(day, candles),
    };
    json!({ "from_ts": first * MILLIS, "after": after, "value": value })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/vwap.rs"]
mod tests;

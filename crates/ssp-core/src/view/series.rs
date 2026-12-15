use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::candles::stock_traded::{StockLeg, StockTraded};
use crate::clock::unix_second;
use crate::view::bars::{BAR_ORIGIN, Bar, Sample, Timeframe, closed_by, day_bars};
use crate::view::candle_bars::{candle_bars, target_grid};
use crate::view::straddle::{StraddlePick, straddle_by};
use crate::view::vwap::{Stamp, closing_minute_stamps, minute_stamps, stamp_by};
use crate::view::{Holds, View};
use time::{Date, Time};

const VOLUME: Column = Column::Quantity(QuantityField::Volume);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriceSeries {
    ChainSpot,
    Option {
        side: Side,
        strike_paise: i64,
    },
    Matrix {
        kind: MatrixKind,
        symbol: String,
        leg: Leg,
    },
    MatrixFuture {
        kind: MatrixKind,
        symbol: String,
        expiry: Date,
    },
    Straddle(StraddlePick),
}

#[derive(Debug, Clone)]
pub(super) struct TrackedBars {
    pub(super) series: PriceSeries,
    pub(super) timeframe: Timeframe,
    pub(super) lookback: usize,
    pub(super) bars: Vec<Bar>,
    pub(super) stamps: Vec<Stamp>,
}

impl PriceSeries {
    pub fn samples<D: Holds>(&self, view: &View<'_, D>) -> Vec<Sample> {
        let Some(now) = view.now else {
            return Vec::new();
        };
        self.all_samples(&view.days)
            .into_iter()
            .take_while(|sample| sample.second <= now)
            .collect()
    }

    fn all_samples(&self, days: &impl Holds) -> Vec<Sample> {
        match self {
            Self::ChainSpot => days.chain().map_or_else(Vec::new, |day| {
                (0..day.len())
                    .map(|frame| Sample {
                        second: day.second(frame),
                        ltp: day.spot(frame),
                        volume: None,
                    })
                    .collect()
            }),
            Self::Option { side, strike_paise } => days.chain().map_or_else(Vec::new, |day| {
                (0..day.len())
                    .map(|frame| {
                        let position = day.strikes(frame).binary_search(strike_paise).ok();
                        let volume = position
                            .filter(|_| day.holds(VOLUME))
                            .map(|p| day.quantity(frame, *side, QuantityField::Volume, p));
                        Sample {
                            second: day.second(frame),
                            ltp: position
                                .and_then(|p| day.price(frame, *side, PriceField::Ltp, p))
                                .filter(|_| volume != Some(0)),
                            volume,
                        }
                    })
                    .collect()
            }),
            Self::Straddle(pick) => days.chain().map_or_else(Vec::new, |day| {
                (0..day.len())
                    .map(|frame| Sample {
                        second: day.second(frame),
                        ltp: straddle_by(day, frame, *pick),
                        volume: None,
                    })
                    .collect()
            }),
            Self::Matrix { kind, symbol, leg } => {
                matrix_samples(days, *kind, symbol, |_, _, _| Some(*leg))
            }
            Self::MatrixFuture {
                kind,
                symbol,
                expiry,
            } => matrix_samples(days, *kind, symbol, |day, frame, row| {
                Leg::ALL
                    .into_iter()
                    .find(|leg| day.expiry(frame, row, *leg) == Some(*expiry))
            }),
        }
    }
}

fn matrix_samples(
    days: &impl Holds,
    kind: MatrixKind,
    symbol: &str,
    leg: impl Fn(&MatrixDay, usize, usize) -> Option<Leg>,
) -> Vec<Sample> {
    let Some(day) = days.matrices().iter().find(|day| day.kind() == kind) else {
        return Vec::new();
    };
    let row = day.row_of(symbol);
    (0..day.len())
        .map(|frame| {
            let selected = row.and_then(|row| leg(day, frame, row).map(|leg| (row, leg)));
            let volume = selected.and_then(|(row, leg)| {
                let traded =
                    day.holds(VOLUME) && !(kind == MatrixKind::IndexFno && leg == Leg::Spot);
                traded
                    .then(|| day.quantity(frame, row, leg, QuantityField::Volume))
                    .flatten()
            });
            Sample {
                second: day.second(frame),
                ltp: selected
                    .and_then(|(row, leg)| day.price(frame, row, leg, PriceField::Ltp))
                    .filter(|_| volume != Some(0)),
                volume,
            }
        })
        .collect()
}

fn stock_leg(series: &PriceSeries) -> Option<(&str, StockLeg)> {
    match series {
        PriceSeries::Matrix {
            kind: MatrixKind::Stocks,
            symbol,
            leg,
        } => Some((symbol, StockLeg::Leg(*leg))),
        PriceSeries::MatrixFuture {
            kind: MatrixKind::Stocks,
            symbol,
            expiry,
        } => Some((symbol, StockLeg::Expiry(*expiry))),
        _ => None,
    }
}

fn stock_pick<'s>(series: &'s PriceSeries, traded: &'s StockTraded) -> Option<(&'s str, StockLeg)> {
    match series {
        PriceSeries::ChainSpot => Some((traded.symbol(), StockLeg::Leg(Leg::Spot))),
        _ => stock_leg(series),
    }
}

fn candle_volumes(series: &PriceSeries, days: &impl Holds) -> Option<Vec<(u64, Option<u64>)>> {
    match series {
        PriceSeries::Option { side, strike_paise } => {
            Some(days.candle_minutes()?.option_volumes(*side, *strike_paise))
        }
        _ => {
            let traded = days.stock_traded()?;
            let (symbol, pick) = stock_pick(series, traded)?;
            traded.volumes(symbol, pick)
        }
    }
}

fn candle_stamps(series: &PriceSeries, days: &impl Holds) -> Option<Vec<Stamp>> {
    match series {
        PriceSeries::Option { side, strike_paise } => {
            Some(days.candle_minutes()?.option_stamps(*side, *strike_paise))
        }
        _ => {
            let traded = days.stock_traded()?;
            let (symbol, pick) = stock_pick(series, traded)?;
            traded.stamps(symbol, pick)
        }
    }
}

impl<'r, D: Holds> View<'r, D> {
    pub fn track_bars(
        &mut self,
        series: PriceSeries,
        timeframe: Timeframe,
        close: Time,
        lookback: usize,
    ) -> usize {
        let track = self.tracked.len();
        let date = self.days.date();
        let samples = series.all_samples(&self.days);
        let close = unix_second(date, close);
        let on_candles = self.days.walked().zip(target_grid(timeframe, close));
        let volumes = candle_volumes(&series, &self.days);
        let bars = match on_candles {
            Some((walked, target)) => {
                let read = (self.days.built(), volumes.as_deref());
                candle_bars((walked.grid, target), read, &samples)
            }
            None => day_bars(date, timeframe, close, samples.iter().copied()),
        };
        let origin = unix_second(date, BAR_ORIGIN);
        let stamps = candle_stamps(&series, &self.days).unwrap_or_else(|| match on_candles {
            Some(_) => closing_minute_stamps(origin, &samples),
            None => minute_stamps(origin, &samples),
        });
        self.tracked.push(TrackedBars {
            series,
            timeframe,
            lookback,
            bars,
            stamps,
        });
        track
    }

    pub fn vwap_by(&self, track: usize, second: u64) -> Option<f64> {
        if second > self.now? {
            return None;
        }
        stamp_by(&self.tracked.get(track)?.stamps, second)
    }

    pub fn bars(&self, track: usize) -> Option<&[Bar]> {
        let track = self.tracked.get(track)?;
        let visible = closed_by(&track.bars, self.now?);
        (visible.len() >= track.lookback).then_some(visible)
    }

    pub fn warm_bars(&self, track: usize) -> &[Bar] {
        let origin = unix_second(self.days.date(), BAR_ORIGIN);
        self.tracked.get(track).map_or(&[], |track| {
            &track.bars[..track.bars.partition_point(|bar| bar.start < origin)]
        })
    }

    pub fn bar_shortage(&self, track: usize) -> Option<usize> {
        let track = self.tracked.get(track)?;
        let known = self.now.map_or(0, |now| closed_by(&track.bars, now).len());
        Some(track.lookback.saturating_sub(known))
    }

    pub(super) fn warm_shortages(&self) -> Vec<(usize, usize)> {
        let origin = unix_second(self.days.date(), BAR_ORIGIN);
        self.tracked
            .iter()
            .enumerate()
            .filter_map(|(id, track)| {
                let known = track.bars.partition_point(|bar| bar.start < origin);
                let missing = track.lookback.saturating_sub(known);
                (missing > 0).then_some((id, missing))
            })
            .collect()
    }

    pub(super) fn clear_warmup(&mut self) {
        let origin = unix_second(self.days.date(), BAR_ORIGIN);
        for track in &mut self.tracked {
            track.bars.retain(|bar| bar.start >= origin);
        }
    }

    pub(super) fn seed_bars(&mut self, id: usize, bars: &[Bar]) {
        let origin = unix_second(self.days.date(), BAR_ORIGIN);
        let track = &mut self.tracked[id];
        let warm = track.bars.partition_point(|bar| bar.start < origin);
        let mut current = track.bars.split_off(warm);
        track.bars.extend_from_slice(bars);
        track.bars.sort_by_key(|bar| bar.start);
        track.bars.dedup_by_key(|bar| bar.start);
        let discard = track.bars.len().saturating_sub(track.lookback);
        track.bars.drain(..discard);
        track.bars.append(&mut current);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/series.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/series_vwap.rs"]
mod vwap_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/series_candles.rs"]
mod candle_tests;

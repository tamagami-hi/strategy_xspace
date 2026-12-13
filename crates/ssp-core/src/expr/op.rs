use super::ast::{Arith, Comparison, Direction, Logic};
use super::indicators::{
    BarIndicator, Indicator, Lookback, Memory, OpeningRange, PcrScope, PivotKind, PivotLevel,
    RealisedVol, Spike, atm_iv, iv_rank, oi_change, pivot, put_call_ratio,
};
use super::market::{
    Bar, Greek, LegField, Market, OptionRef, PriceField, QuantityField, Since, Source, StraddleRef,
    Strike,
};
use super::value::{self, Value};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Clock {
    Constant,
    Scalar,
    Second,
    Feed(usize),
}

impl Clock {
    pub(super) fn is_series(self) -> bool {
        matches!(self, Self::Second | Self::Feed(_))
    }

    pub(super) fn join(self, other: Self) -> Self {
        match (self, other) {
            (Self::Constant, clock) | (clock, Self::Constant) => clock,
            (Self::Scalar, clock) | (clock, Self::Scalar) => clock,
            (Self::Feed(a), Self::Feed(b)) if a == b => Self::Feed(a),
            _ => Self::Second,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BarPart {
    Open,
    High,
    Low,
    Close,
    Volume,
}

impl BarPart {
    fn of(self, bar: &Bar) -> Value {
        match self {
            Self::Open => Value::Price(bar.open),
            Self::High => Value::Price(bar.high),
            Self::Low => Value::Price(bar.low),
            Self::Close => Value::Price(bar.close),
            Self::Volume => Value::from_number(bar.volume.map(|volume| volume as f64)),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Cross {
    pub(super) direction: Direction,
    pub(super) left: usize,
    pub(super) right: usize,
    pub(super) previous: Option<(Value, Value)>,
}

impl Cross {
    fn crossed(&self, now: (&Value, &Value), before: &(Value, Value)) -> Value {
        let (Some(a_now), Some(b_now)) = (now.0.number(), now.1.number()) else {
            return Value::Unknown;
        };
        let (Some(a_before), Some(b_before)) = (before.0.number(), before.1.number()) else {
            return Value::Unknown;
        };
        Value::Bool(match self.direction {
            Direction::Above => a_before <= b_before && a_now > b_now,
            Direction::Below => a_before >= b_before && a_now < b_now,
        })
    }

    fn run(&mut self, frame: &Frame) -> Value {
        let now = (&frame.values[self.left], &frame.values[self.right]);
        if !frame.fresh[self.left] && !frame.fresh[self.right] {
            let before = self
                .previous
                .get_or_insert_with(|| (now.0.clone(), now.1.clone()));
            let known = [&before.0, &before.1, now.0, now.1]
                .iter()
                .all(|v| v.is_known());
            return if known {
                Value::Bool(false)
            } else {
                Value::Unknown
            };
        }
        let result = match &self.previous {
            Some(before) => self.crossed(now, before),
            None => Value::Unknown,
        };
        self.previous = Some((now.0.clone(), now.1.clone()));
        result
    }
}

#[derive(Debug, Clone)]
pub(super) struct Lag {
    pub(super) input: usize,
    pub(super) samples: usize,
    pub(super) history: VecDeque<Value>,
}

impl Lag {
    fn run(&mut self, frame: &Frame) -> Value {
        self.history.push_back(frame.values[self.input].clone());
        if self.history.len() > self.samples + 1 {
            self.history.pop_front();
        }
        if self.history.len() == self.samples + 1 {
            self.history[0].clone()
        } else {
            Value::Unknown
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum Op {
    Constant(Value),
    Time,
    Dte,
    Weekday,
    Price(Source, PriceField),
    Mid(Source),
    Quantity(Source, QuantityField),
    Greek(OptionRef, Greek),
    Straddle(StraddleRef),
    StraddleVwap(Strike),
    AtmIv,
    Vix(Option<String>),
    Leg(String, LegField),
    CombinedPremium,
    Mtm,
    BarField(BarPart),
    Negate(usize),
    Arith(Arith, usize, usize),
    Compare(Comparison, usize, usize),
    Logic(Logic, usize, usize),
    Not(usize),
    Crosses(Cross),
    Lag(Lag),
    Lookback(usize, Lookback),
    Memory(usize, usize, Memory),
    Indicator(usize, Indicator),
    BarIndicator(BarIndicator),
    Vwap(usize),
    OpeningRange(usize, OpeningRange),
    RealisedVol(usize, u32, RealisedVol),
    Spike(usize, Spike),
    Pivot(Source, PivotKind, PivotLevel),
    OiChange(Source, Since),
    PutCallRatio(QuantityField, PcrScope),
    IvRank(usize),
    FirstKnown(Vec<usize>),
}

#[derive(Debug, Clone)]
pub(super) struct Slot {
    pub(super) op: Op,
    pub(super) clock: Clock,
}

pub(super) struct Frame<'a> {
    pub(super) values: &'a [Value],
    pub(super) fresh: &'a [bool],
    pub(super) market: Option<&'a dyn Market>,
    pub(super) bar: Option<&'a Bar>,
    pub(super) second: u64,
}

fn read(op: &Op, market: &dyn Market) -> Value {
    match op {
        Op::Time => Value::Time(market.time()),
        Op::Dte => Value::from_number(market.dte().map(|days| days as f64)),
        Op::Weekday => Value::Text(market.weekday().into()),
        Op::Price(source, field) => Value::from_price(market.price(source, *field)),
        Op::Mid(source) => {
            let bid = market.price(source, PriceField::Bid);
            let ask = market.price(source, PriceField::Ask);
            let mid = bid
                .zip(ask)
                .map(|(bid, ask)| (bid as f64 + ask as f64) / 2.0);
            Value::from_number(mid)
        }
        Op::Quantity(source, field) => Value::from_number(
            market
                .quantity(source, *field)
                .map(|quantity| quantity as f64),
        ),
        Op::Greek(option, greek) => Value::from_number(market.greek(option, *greek)),
        Op::Straddle(reference) => Value::from_price(market.straddle(*reference)),
        Op::StraddleVwap(strike) => Value::from_number(market.straddle_vwap(*strike)),
        Op::AtmIv => Value::from_number(atm_iv(market)),
        Op::Vix(origin) => Value::from_number(market.vix(origin.as_deref())),
        Op::Leg(id, field) => Value::from_price(market.leg(id, *field)),
        Op::CombinedPremium => Value::from_price(market.combined_premium()),
        Op::Mtm => Value::from_price(market.mtm()),
        Op::Pivot(source, kind, level) => {
            let range = market.previous_day(source);
            Value::from_number(range.map(|range| pivot(&range, *kind, *level)))
        }
        Op::OiChange(source, since) => Value::from_number(oi_change(market, source, *since)),
        Op::PutCallRatio(field, scope) => {
            Value::from_number(put_call_ratio(market, *field, *scope))
        }
        Op::IvRank(days) => Value::from_number(iv_rank(market, *days)),
        _ => Value::Unknown,
    }
}

fn annualised(deviation: Option<f64>, every: u32, market: Option<&dyn Market>) -> Value {
    let seconds = market.and_then(|market| market.session_seconds_per_year());
    let scale = seconds.map(|seconds| (seconds / f64::from(every)).sqrt());
    Value::from_number(
        deviation
            .zip(scale)
            .map(|(deviation, scale)| deviation * scale),
    )
}

impl Op {
    pub(super) fn is_session_bound(&self) -> bool {
        matches!(self, Self::Vwap(_))
    }

    pub(super) fn remembers(&self) -> bool {
        matches!(
            self,
            Self::Crosses(_)
                | Self::Lag(_)
                | Self::Lookback(..)
                | Self::Memory(..)
                | Self::Indicator(..)
                | Self::BarIndicator(_)
                | Self::BarField(_)
                | Self::Vwap(_)
                | Self::StraddleVwap(_)
                | Self::OpeningRange(..)
                | Self::RealisedVol(..)
                | Self::Spike(..)
                | Self::Pivot(..)
                | Self::OiChange(..)
                | Self::IvRank(_)
        )
    }

    pub(super) fn inputs(&self) -> Vec<usize> {
        match self {
            Self::Negate(input)
            | Self::Not(input)
            | Self::Lookback(input, _)
            | Self::Indicator(input, _)
            | Self::OpeningRange(input, _)
            | Self::RealisedVol(input, ..)
            | Self::Spike(input, _) => vec![*input],
            Self::Arith(_, left, right)
            | Self::Compare(_, left, right)
            | Self::Logic(_, left, right)
            | Self::Memory(left, right, _) => vec![*left, *right],
            Self::Crosses(cross) => vec![cross.left, cross.right],
            Self::Lag(lag) => vec![lag.input],
            Self::FirstKnown(inputs) => inputs.clone(),
            Self::Constant(_)
            | Self::Time
            | Self::Dte
            | Self::Weekday
            | Self::Price(..)
            | Self::Mid(_)
            | Self::Quantity(..)
            | Self::Greek(..)
            | Self::Straddle(_)
            | Self::StraddleVwap(_)
            | Self::AtmIv
            | Self::Vix(_)
            | Self::Leg(..)
            | Self::CombinedPremium
            | Self::Mtm
            | Self::BarField(_)
            | Self::BarIndicator(_)
            | Self::Vwap(_)
            | Self::Pivot(..)
            | Self::OiChange(..)
            | Self::PutCallRatio(..)
            | Self::IvRank(_) => Vec::new(),
        }
    }

    pub(super) fn moved(self, to: &[usize]) -> Self {
        let at = |slot: usize| to[slot];
        match self {
            Self::Negate(input) => Self::Negate(at(input)),
            Self::Not(input) => Self::Not(at(input)),
            Self::Arith(op, left, right) => Self::Arith(op, at(left), at(right)),
            Self::Compare(op, left, right) => Self::Compare(op, at(left), at(right)),
            Self::Logic(op, left, right) => Self::Logic(op, at(left), at(right)),
            Self::Memory(first, kept, state) => Self::Memory(at(first), at(kept), state),
            Self::Lookback(input, state) => Self::Lookback(at(input), state),
            Self::Indicator(input, state) => Self::Indicator(at(input), state),
            Self::OpeningRange(input, state) => Self::OpeningRange(at(input), state),
            Self::RealisedVol(input, every, state) => Self::RealisedVol(at(input), every, state),
            Self::Spike(input, state) => Self::Spike(at(input), state),
            Self::FirstKnown(inputs) => Self::FirstKnown(inputs.into_iter().map(at).collect()),
            Self::Crosses(cross) => Self::Crosses(Cross {
                left: at(cross.left),
                right: at(cross.right),
                ..cross
            }),
            Self::Lag(lag) => Self::Lag(Lag {
                input: at(lag.input),
                ..lag
            }),
            Self::Constant(_)
            | Self::Time
            | Self::Dte
            | Self::Weekday
            | Self::Price(..)
            | Self::Mid(_)
            | Self::Quantity(..)
            | Self::Greek(..)
            | Self::Straddle(_)
            | Self::StraddleVwap(_)
            | Self::AtmIv
            | Self::Vix(_)
            | Self::Leg(..)
            | Self::CombinedPremium
            | Self::Mtm
            | Self::BarField(_)
            | Self::BarIndicator(_)
            | Self::Vwap(_)
            | Self::Pivot(..)
            | Self::OiChange(..)
            | Self::PutCallRatio(..)
            | Self::IvRank(_) => self,
        }
    }

    pub(super) fn run(&mut self, frame: &Frame) -> Value {
        let values = frame.values;
        match self {
            Self::Constant(value) => value.clone(),
            Self::BarField(part) => frame.bar.map_or(Value::Unknown, |bar| part.of(bar)),
            Self::Negate(input) => value::negate(&values[*input]),
            Self::Arith(op, left, right) => value::arithmetic(*op, &values[*left], &values[*right]),
            Self::Compare(op, left, right) => value::compare(*op, &values[*left], &values[*right]),
            Self::Logic(Logic::And, left, right) => value::and(&values[*left], &values[*right]),
            Self::Logic(Logic::Or, left, right) => value::or(&values[*left], &values[*right]),
            Self::Not(input) => value::not(&values[*input]),
            Self::Crosses(cross) => cross.run(frame),
            Self::FirstKnown(inputs) => inputs
                .iter()
                .map(|input| &values[*input])
                .find(|value| value.is_known())
                .map_or(Value::Unknown, Value::clone),
            Self::Lag(lag) => lag.run(frame),
            Self::Lookback(input, state) => state.push(&values[*input], frame.second),
            Self::Memory(first, kept, state) => {
                state.push(&values[*first], &values[*kept], frame.second)
            }
            Self::Indicator(input, state) => {
                Value::from_number(state.push(values[*input].number()))
            }
            Self::BarIndicator(state) => {
                Value::from_number(frame.bar.and_then(|bar| state.push(bar)))
            }
            Self::Vwap(feed) => {
                let read = frame.market.zip(frame.bar);
                Value::from_number(read.and_then(|(market, bar)| market.vwap(*feed, bar.end)))
            }
            Self::OpeningRange(input, state) => {
                let time = frame.market.map(|market| market.time());
                let sample = values[*input].number();
                Value::from_number(time.and_then(|time| state.push(sample, time)))
            }
            Self::Spike(input, state) => {
                let market = frame.market;
                let pushed =
                    market.and_then(|market| state.push(&values[*input], frame.second, market));
                Value::from_number(pushed)
            }
            Self::RealisedVol(input, every, state) => {
                let deviation = state.push(values[*input].number(), frame.second);
                annualised(deviation, *every, frame.market)
            }
            reading => frame
                .market
                .map_or(Value::Unknown, |market| read(reading, market)),
        }
    }
}

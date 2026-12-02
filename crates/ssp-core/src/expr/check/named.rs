use super::composite::Composite;
use super::series::strike_of;
use super::{Checker, Scalar};
use crate::expr::ast::Expr;
use crate::expr::env::{DataMode, Underlying};
use crate::expr::indicators::{Ago, Extreme, LastWhen, Lookback, Memory, Reach, SpikeRule};
use crate::expr::market::{MinuteSeries, OptionRef, Side, Source, StraddleRef, Strike};
use crate::expr::op::{Clock, Op};
use crate::expr::program::{ExtraColumn, Timeframe};
use crate::expr::value::{Value, ValueType};

const SECONDS_PER_MINUTE: u32 = 60;
const SECONDS_PER_DAY: u32 = 86_400;
const SIDES: [Side; 2] = [Side::Call, Side::Put];

fn both_sides(strike: Strike) -> [Source; 2] {
    SIDES.map(|side| Source::Option(OptionRef { strike, side }))
}

impl Checker<'_> {
    fn samples_within(&self, clock: Clock, span: u32) -> usize {
        let every = match clock {
            Clock::Feed(feed) => match self.feeds[feed].timeframe {
                Timeframe::Minutes(minutes) => u32::from(minutes) * SECONDS_PER_MINUTE,
                Timeframe::Day => SECONDS_PER_DAY,
            },
            _ => return 0,
        };
        span.div_ceil(every) as usize
    }

    pub(super) fn lookback(
        &mut self,
        name: &str,
        arguments: &[Expr],
        offset: usize,
    ) -> Option<Scalar> {
        let [series, span] = self.arity(name, arguments, offset)?;
        let input = self.series_input(name, series);
        let span = self.duration_argument(span);
        let (input, span) = (input?, span?);
        let state = match name {
            "lowest" => Lookback::Extreme(Extreme::new(Reach::Lowest, span)),
            "highest" => Lookback::Extreme(Extreme::new(Reach::Highest, span)),
            _ => Lookback::Ago(Ago::new(span)),
        };
        let needs = input.needs + self.samples_within(input.clock, span);
        let op = Op::Lookback(input.slot, state);
        Some(self.push(op, input.clock, input.ty, needs))
    }

    pub(super) fn memory(
        &mut self,
        name: &str,
        arguments: &[Expr],
        offset: usize,
    ) -> Option<Scalar> {
        let [first, kept, span] = self.arity(name, arguments, offset)?;
        let first = self.remembered_by(name, first);
        let kept = self.kept_value(name, kept);
        let span = self.window(span);
        let (first, kept, span) = (first?, kept?, span?);
        let clock = first.clock.join(kept.clock);
        if !clock.is_series() {
            return self.refuse_input(offset, format!("{name} reads a series"));
        }
        let state = match name {
            "last_when" => Memory::LastWhen(LastWhen::new(span)),
            "at_lowest" => Memory::At(Extreme::new(Reach::Lowest, span)),
            _ => Memory::At(Extreme::new(Reach::Highest, span)),
        };
        let needs = first.needs.max(kept.needs) + self.samples_within(clock, span);
        let op = Op::Memory(first.slot, kept.slot, state);
        Some(self.push(op, clock, kept.ty, needs))
    }

    fn remembered_by(&mut self, name: &str, expr: &Expr) -> Option<Scalar> {
        if name == "last_when" {
            return self.boolean(expr);
        }
        let scalar = self.value(expr)?;
        if scalar.is_numeric() {
            return Some(scalar);
        }
        self.refuse_type(expr.offset, format!("{name} compares prices or numbers"))
    }

    fn kept_value(&mut self, name: &str, expr: &Expr) -> Option<Scalar> {
        let scalar = self.value(expr)?;
        if scalar.is_numeric() {
            return Some(scalar);
        }
        self.refuse_type(expr.offset, format!("{name} keeps a price or a number"))
    }

    fn window(&mut self, expr: &Expr) -> Option<u32> {
        let scalar = self.value(expr)?;
        if scalar.ty != ValueType::Duration {
            return self.refuse_type(expr.offset, "expected a duration");
        }
        match self.constant_of(&scalar) {
            Some(Value::Duration(seconds)) if *seconds > 0 => Some(*seconds),
            _ => self.refuse_input(expr.offset, "expected a positive duration"),
        }
    }

    pub(super) fn straddle_ref(
        &mut self,
        arguments: &[Expr],
        offset: usize,
    ) -> Option<StraddleRef> {
        let [reference] = self.arity("straddle", arguments, offset)?;
        let text = self.text_argument(reference)?;
        let chosen = match text.as_str() {
            "min" => Some(StraddleRef::Cheapest),
            other => strike_of(other).map(StraddleRef::At),
        };
        if chosen.is_none() {
            let message = "expected \"atm\", \"atm+N\", \"atm-N\", \"strike:<rupees>\" or \"min\"";
            return self.refuse_type(reference.offset, message);
        }
        chosen
    }

    pub(super) fn straddle(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let chosen = self.straddle_ref(arguments, offset)?;
        self.straddle_of(chosen, offset)
    }

    pub(super) fn straddle_vwap(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [reference] = self.arity("straddle_vwap", arguments, offset)?;
        let text = self.text_argument(reference)?;
        let chosen =
            strike_of(&text).filter(|strike| matches!(strike, Strike::Atm(0) | Strike::Exact(_)));
        let Some(strike) = chosen else {
            return self.refuse_type(reference.offset, "expected \"atm\" or \"strike:<rupees>\"");
        };
        self.paired(offset)?;
        self.named_sources.extend(both_sides(strike));
        self.columns.insert(ExtraColumn::Volume);
        self.straddle_vwaps.insert(strike);
        Some(self.read(Op::StraddleVwap(strike), ValueType::Number))
    }

    pub(super) fn paired(&mut self, offset: usize) -> Option<()> {
        if self.env.data_mode == Some(DataMode::Ohlc) {
            let message = "an ohlc run's candles hold no frame to pair a straddle on";
            return self.refuse_type(offset, message);
        }
        Some(())
    }

    fn straddle_of(&mut self, chosen: StraddleRef, offset: usize) -> Option<Scalar> {
        self.paired(offset)?;
        let strike = match chosen {
            StraddleRef::At(strike) => strike,
            StraddleRef::Cheapest => Strike::Atm(0),
        };
        self.named_sources.extend(both_sides(strike));
        Some(self.read(Op::Straddle(chosen), ValueType::Price))
    }

    pub(super) fn atm_iv(&mut self, offset: usize) -> Option<Scalar> {
        self.quote_field(offset)?;
        self.sources.extend(both_sides(Strike::Atm(0)));
        Some(self.read(Op::AtmIv, ValueType::Number))
    }

    fn minute_series(&mut self, expr: &Expr, text: &str) -> Option<(MinuteSeries, Scalar)> {
        Some(match text {
            "spot" => (MinuteSeries::Spot, self.name("spot", expr.offset)?),
            "atm_straddle" => {
                let atm = StraddleRef::At(Strike::Atm(0));
                (
                    MinuteSeries::AtmStraddle,
                    self.straddle_of(atm, expr.offset)?,
                )
            }
            "min_straddle" => {
                let cheapest = StraddleRef::Cheapest;
                (
                    MinuteSeries::MinStraddle,
                    self.straddle_of(cheapest, expr.offset)?,
                )
            }
            "atm_iv" => (MinuteSeries::AtmIv, self.atm_iv(expr.offset)?),
            _ => {
                let message = "expected \"spot\", \"atm_straddle\", \"min_straddle\" or \"atm_iv\"";
                return self.refuse_type(expr.offset, message);
            }
        })
    }

    pub(super) fn spike(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [series, window, days, settle] = self.arity("spike", arguments, offset)?;
        let text = self.text_argument(series);
        let window = self.duration_argument(window);
        let days = self.length(days);
        let settle = self.duration_argument(settle);
        let (text, window, days, settle) = (text?, window?, days?, settle?);
        if self.env.underlying == Underlying::Stock {
            return self.refuse_input(offset, "spike reads an index's per-minute market table");
        }
        let (series_read, input) = self.minute_series(series, &text)?;
        let rule = SpikeRule {
            series: series_read,
            window,
            days,
            settle,
        };
        Some(Composite::Spike { input, rule })
    }
}

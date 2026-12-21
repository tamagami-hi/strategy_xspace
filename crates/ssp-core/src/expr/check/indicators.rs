use super::ohlc::OnCandles;
use super::{Checker, Scalar, Typed};
use crate::expr::ast::{Expr, Kind};
use crate::expr::env::{ParamValue, Underlying};
use crate::expr::error::ExprError;
use crate::expr::indicators::{
    Atr, BarIndicator, Deviation, Indicator, PcrScope, RealisedVol, Rsi, Seeded, Sma, Wma,
};
use crate::expr::market::{Greek, QuantityField, Since, Source};
use crate::expr::op::{Clock, Op};
use crate::expr::parser::MAX_SAMPLES;
use crate::expr::program::{ExtraColumn, Timeframe};
use crate::expr::value::{Value, ValueType};

impl Checker<'_> {
    pub(super) fn refuse_input<T>(
        &mut self,
        offset: usize,
        message: impl Into<String>,
    ) -> Option<T> {
        self.refuse(ExprError::indicator_input(offset, message))
    }

    pub(super) fn series_input(&mut self, name: &str, expr: &Expr) -> Option<Scalar> {
        let message = format!("{name} reads a series of prices or numbers");
        let typed = self.check(expr)?;
        if matches!(typed, Typed::Bars { .. }) {
            return self.refuse_input(expr.offset, message);
        }
        let scalar = self.as_value(typed, expr.offset)?;
        if scalar.clock.is_series() && scalar.is_numeric() {
            return Some(scalar);
        }
        self.refuse_input(expr.offset, message)
    }

    pub(super) fn bars_input(&mut self, name: &str, expr: &Expr) -> Option<usize> {
        match self.check(expr)? {
            Typed::Bars { feed, lag: 0 } => Some(feed),
            _ => self.refuse_input(expr.offset, format!("{name} reads a bar series")),
        }
    }

    pub(super) fn length(&mut self, expr: &Expr) -> Option<usize> {
        let scalar = self.value(expr)?;
        let length = scalar.written_text().and_then(|text| text.parse().ok());
        self.within_samples(expr, length)
    }

    fn within_samples(&mut self, expr: &Expr, length: Option<usize>) -> Option<usize> {
        match length.filter(|length| (1..=MAX_SAMPLES).contains(length)) {
            Some(length) => Some(length),
            None => {
                let message = format!("expected a whole length from 1 to {MAX_SAMPLES}");
                self.refuse_input(expr.offset, message)
            }
        }
    }

    pub(super) fn period(&mut self, expr: &Expr, input: Option<&Scalar>) -> Option<usize> {
        let Some(seconds) = self.written_seconds(expr) else {
            return self.length(expr);
        };
        if input.is_some_and(|input| matches!(input.clock, Clock::Feed(_))) {
            let message = "a length over bars counts bars: write a number";
            return self.refuse_input(expr.offset, message);
        }
        let samples = self.run_samples(expr.offset, seconds)?;
        self.within_samples(expr, Some(samples))
    }

    pub(super) fn written_seconds(&self, expr: &Expr) -> Option<u32> {
        match &expr.kind {
            Kind::Duration(seconds) => Some(*seconds),
            Kind::Call(name, arguments) if name == "param" => match arguments.as_slice() {
                [declared] => self.declared_seconds(declared),
                _ => None,
            },
            _ => None,
        }
    }

    fn declared_seconds(&self, declared: &Expr) -> Option<u32> {
        let Kind::Text(name) = &declared.kind else {
            return None;
        };
        let parameters = &self.env.parameters;
        match parameters.iter().find(|param| param.name == *name)?.value {
            ParamValue::Duration(seconds) => Some(seconds),
            _ => None,
        }
    }

    pub(super) fn factor(&mut self, expr: &Expr) -> Option<f64> {
        let scalar = self.value(expr)?;
        let factor = scalar.written_text().and_then(|text| text.parse().ok());
        match factor.filter(|factor: &f64| *factor > 0.0) {
            Some(factor) => Some(factor),
            None => self.refuse_input(expr.offset, "expected a positive number"),
        }
    }

    pub(super) fn duration_argument(&mut self, expr: &Expr) -> Option<u32> {
        let scalar = self.value(expr)?;
        match self.constant_of(&scalar) {
            Some(Value::Duration(seconds)) if *seconds > 0 => Some(*seconds),
            _ => self.refuse_input(expr.offset, "expected a positive duration"),
        }
    }

    pub(super) fn time_argument(&mut self, expr: &Expr) -> Option<u32> {
        let scalar = self.value(expr)?;
        match self.constant_of(&scalar) {
            Some(Value::Time(seconds)) => Some(*seconds),
            _ => self.refuse_type(expr.offset, "expected a time"),
        }
    }

    pub(super) fn indicator_on(
        &mut self,
        input: &Scalar,
        state: Indicator,
        known_from: usize,
    ) -> Scalar {
        let needs = input.needs + known_from - 1;
        let op = Op::Indicator(input.slot, state);
        self.push(op, input.clock, ValueType::Number, needs)
    }

    pub(super) fn bar_indicator(
        &mut self,
        feed: usize,
        state: BarIndicator,
        known_from: usize,
    ) -> Scalar {
        let op = Op::BarIndicator(state);
        self.push(op, Clock::Feed(feed), ValueType::Number, known_from)
    }

    fn average(&mut self, name: &str, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [series, length] = self.arity(name, arguments, offset)?;
        let input = self.series_input(name, series);
        let period = self.period(length, input.as_ref());
        let (input, period) = (input?, period?);
        let (state, known_from) = match name {
            "sma" => (Indicator::Sma(Sma::new(period)), period),
            "ema" => (Indicator::Ema(Seeded::ema(period)), period),
            "wma" => (Indicator::Wma(Wma::new(period)), period),
            "stdev" if period < 2 => {
                return self.refuse_input(length.offset, "a sample deviation needs 2 values");
            }
            "stdev" => (Indicator::Deviation(Deviation::new(period)), period),
            _ => (Indicator::Rsi(Rsi::new(period)), period + 1),
        };
        Some(self.indicator_on(&input, state, known_from))
    }

    fn ln(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [value] = self.arity("ln", arguments, offset)?;
        let input = self.value(value)?;
        if !input.is_numeric() {
            return self.refuse_input(value.offset, "ln reads a price or a number");
        }
        Some(self.derived(Op::Ln(input.slot), ValueType::Number, &[&input]))
    }

    fn vwap(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [bars] = self.arity("vwap", arguments, offset)?;
        let feed = self.bars_input("vwap", bars)?;
        if matches!(self.feeds[feed].source, Source::Straddle(_)) {
            let message = "a straddle has no volume of its own: use straddle_vwap(…)";
            return self.refuse_input(bars.offset, message);
        }
        let is_index_spot =
            self.env.underlying == Underlying::Index && self.feeds[feed].source == Source::Spot;
        if is_index_spot {
            return self.refuse_input(bars.offset, "an index has no volume");
        }
        self.columns.insert(ExtraColumn::Volume);
        Some(self.push(Op::Vwap(feed), Clock::Feed(feed), ValueType::Number, 1))
    }

    fn atr(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [bars, length] = self.arity("atr", arguments, offset)?;
        let feed = self.bars_input("atr", bars);
        let period = self.length(length);
        let (feed, period) = (feed?, period?);
        Some(self.bar_indicator(feed, BarIndicator::Atr(Atr::new(period)), period))
    }

    fn realised_vol(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [series, length, every] = self.arity("realised_vol", arguments, offset)?;
        let input = self.series_input("realised_vol", series);
        let period = self.length(length);
        let every_seconds = self.duration_argument(every);
        let (input, period, every_seconds) = (input?, period?, every_seconds?);
        if period < 2 {
            return self.refuse_input(length.offset, "a sample deviation needs 2 returns");
        }
        let samples_per_return = match input.clock {
            Clock::Feed(feed) => match self.feeds[feed].timeframe {
                Timeframe::Minutes(minutes) => {
                    (every_seconds as usize).div_ceil(usize::from(minutes) * 60)
                }
                Timeframe::Day => 1,
            },
            _ => 1,
        };
        let state = RealisedVol::new(period, every_seconds);
        let needs = input.needs + period * samples_per_return;
        let op = Op::RealisedVol(input.slot, every_seconds, state);
        Some(self.push(op, input.clock, ValueType::Number, needs))
    }

    fn greek(
        &mut self,
        greek: Greek,
        name: &str,
        arguments: &[Expr],
        offset: usize,
    ) -> Option<Scalar> {
        let [option] = self.arity(name, arguments, offset)?;
        let source = self.source(option)?;
        let Source::Option(reference) = source else {
            return self.refuse_input(option.offset, format!("{name} reads an option"));
        };
        self.candles_refuse(offset, OnCandles::OptionGreek)?;
        Some(self.read(Op::Greek(reference, greek), ValueType::Number))
    }

    fn iv_rank(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [days] = self.arity("iv_rank", arguments, offset)?;
        let days = self.length(days)?;
        self.candles_refuse(offset, OnCandles::DailyTable)?;
        Some(self.read(Op::IvRank(days), ValueType::Number))
    }

    fn since(&mut self, expr: &Expr) -> Option<Since> {
        let scalar = self.value(expr)?;
        match self.constant_of(&scalar) {
            Some(Value::Text(text)) if text == "day_open" => Some(Since::DayOpen),
            Some(Value::Duration(seconds)) if *seconds > 0 => Some(Since::Ago(*seconds)),
            _ => self.refuse_type(expr.offset, "expected \"day_open\" or a positive duration"),
        }
    }

    fn oi_change(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [contract, since] = self.arity("oi_change", arguments, offset)?;
        let source = self.source(contract);
        let since = self.since(since);
        let (source, since) = (source?, since?);
        if source == Source::Spot {
            return self.refuse_input(contract.offset, "oi_change reads an option or a future");
        }
        self.candles_refuse(offset, OnCandles::NoOpenInterest)?;
        self.columns.insert(ExtraColumn::Oi);
        Some(self.read(Op::OiChange(source, since), ValueType::Number))
    }

    fn pcr(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [field, scope, strikes] = self.arity("pcr", arguments, offset)?;
        let chosen = self.text_argument(field);
        let reach = self.text_argument(scope);
        let (chosen, reach) = (chosen?, reach?);
        let (quantity, column) = match chosen.as_str() {
            "oi" => (QuantityField::Oi, ExtraColumn::Oi),
            "volume" => (QuantityField::Volume, ExtraColumn::Volume),
            _ => return self.refuse_type(field.offset, "expected \"oi\" or \"volume\""),
        };
        let extent = match reach.as_str() {
            "all" => {
                let scalar = self.value(strikes)?;
                if scalar
                    .written_text()
                    .and_then(|text| text.parse::<usize>().ok())
                    .is_none()
                {
                    return self.refuse_input(strikes.offset, "expected a whole number");
                }
                PcrScope::All
            }
            "atm_n" => PcrScope::Around(self.length(strikes)?),
            _ => return self.refuse_type(scope.offset, "expected \"all\" or \"atm_n\""),
        };
        self.candles_refuse(offset, OnCandles::NoOpenInterest)?;
        self.columns.insert(column);
        Some(self.read(Op::PutCallRatio(quantity, extent), ValueType::Number))
    }

    pub(super) fn indicator(
        &mut self,
        name: &str,
        arguments: &[Expr],
        offset: usize,
    ) -> Option<Typed> {
        let scalar = match name {
            "sma" | "ema" | "wma" | "rsi" | "stdev" => self.average(name, arguments, offset)?,
            "ln" => self.ln(arguments, offset)?,
            "vwap" => self.vwap(arguments, offset)?,
            "atr" => self.atr(arguments, offset)?,
            "realised_vol" => self.realised_vol(arguments, offset)?,
            "iv" => self.greek(Greek::Iv, name, arguments, offset)?,
            "delta" => self.greek(Greek::Delta, name, arguments, offset)?,
            "iv_rank" => self.iv_rank(arguments, offset)?,
            "oi_change" => self.oi_change(arguments, offset)?,
            "pcr" => self.pcr(arguments, offset)?,
            "lowest" | "highest" | "ago" => self.lookback(name, arguments, offset)?,
            "last_when" | "at_lowest" | "at_highest" => self.memory(name, arguments, offset)?,
            _ => {
                let composite = self.composite(name, arguments, offset)?;
                return Some(Typed::Composite { composite, lag: 0 });
            }
        };
        Some(Typed::Value(scalar))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/check/indicators.rs"]
mod tests;

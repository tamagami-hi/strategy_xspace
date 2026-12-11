use super::{Checker, Scalar};
use crate::expr::ast::Expr;
use crate::expr::indicators::{
    Adx, AdxPart, BandPart, BarIndicator, Bollinger, Donchian, Indicator, Macd, MacdPart,
    OpeningRange, PivotKind, PivotLevel, RangePart, Spike, SpikePart, SpikeRule, Stoch, StochPart,
    Supertrend, SupertrendPart,
};
use crate::expr::market::Source;
use crate::expr::op::{Clock, Op};
use crate::expr::value::ValueType;

pub(super) enum Composite {
    Macd {
        input: Scalar,
        fast: usize,
        slow: usize,
        signal: usize,
    },
    Bollinger {
        input: Scalar,
        period: usize,
        width: f64,
    },
    Supertrend {
        feed: usize,
        period: usize,
        multiple: f64,
    },
    Adx {
        feed: usize,
        period: usize,
    },
    Stoch {
        feed: usize,
        k_period: usize,
        k_smooth: usize,
        d_period: usize,
    },
    Donchian {
        feed: usize,
        period: usize,
    },
    Pivot {
        source: Source,
        kind: PivotKind,
    },
    OpeningRange {
        input: Scalar,
        start: u32,
        end: u32,
    },
    Spike {
        input: Scalar,
        rule: SpikeRule,
    },
}

impl Composite {
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Macd { .. } => "macd",
            Self::Bollinger { .. } => "bollinger",
            Self::Supertrend { .. } => "supertrend",
            Self::Adx { .. } => "adx",
            Self::Stoch { .. } => "stoch",
            Self::Donchian { .. } => "donchian",
            Self::Pivot { .. } => "pivot",
            Self::OpeningRange { .. } => "opening_range",
            Self::Spike { .. } => "spike",
        }
    }
}

fn band_of(field: &str) -> Option<BandPart> {
    match field {
        "mid" => Some(BandPart::Mid),
        "upper" => Some(BandPart::Upper),
        "lower" => Some(BandPart::Lower),
        _ => None,
    }
}

fn level_of(field: &str) -> Option<PivotLevel> {
    match field {
        "p" => Some(PivotLevel::Pivot),
        "r1" => Some(PivotLevel::Resistance(1)),
        "r2" => Some(PivotLevel::Resistance(2)),
        "r3" => Some(PivotLevel::Resistance(3)),
        "s1" => Some(PivotLevel::Support(1)),
        "s2" => Some(PivotLevel::Support(2)),
        "s3" => Some(PivotLevel::Support(3)),
        _ => None,
    }
}

fn macd_part(field: &str, slow: usize, signal: usize) -> Option<(MacdPart, usize)> {
    match field {
        "line" => Some((MacdPart::Line, slow)),
        "signal" => Some((MacdPart::Signal, slow + signal - 1)),
        "hist" => Some((MacdPart::Hist, slow + signal - 1)),
        _ => None,
    }
}

fn supertrend_part(field: &str) -> Option<SupertrendPart> {
    match field {
        "line" => Some(SupertrendPart::Line),
        "direction" => Some(SupertrendPart::Direction),
        _ => None,
    }
}

fn adx_part(field: &str, period: usize) -> Option<(AdxPart, usize)> {
    match field {
        "adx" => Some((AdxPart::Adx, 2 * period)),
        "plus_di" => Some((AdxPart::PlusDi, period + 1)),
        "minus_di" => Some((AdxPart::MinusDi, period + 1)),
        _ => None,
    }
}

fn stoch_part(field: &str) -> Option<StochPart> {
    match field {
        "k" => Some(StochPart::K),
        "d" => Some(StochPart::D),
        _ => None,
    }
}

fn spike_part(field: &str) -> Option<SpikePart> {
    match field {
        "up" => Some(SpikePart::Up),
        "down" => Some(SpikePart::Down),
        _ => None,
    }
}

fn range_part(field: &str) -> Option<RangePart> {
    match field {
        "high" => Some(RangePart::High),
        "low" => Some(RangePart::Low),
        _ => None,
    }
}

impl Checker<'_> {
    fn macd(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [series, fast, slow, signal] = self.arity("macd", arguments, offset)?;
        let input = self.series_input("macd", series);
        let fast_period = self.period(fast, input.as_ref());
        let slow_period = self.period(slow, input.as_ref());
        let signal = self.period(signal, input.as_ref());
        let (input, fast_period, slow_period, signal) =
            (input?, fast_period?, slow_period?, signal?);
        if fast_period >= slow_period {
            return self.refuse_input(fast.offset, "macd's fast length is below its slow one");
        }
        Some(Composite::Macd {
            input,
            fast: fast_period,
            slow: slow_period,
            signal,
        })
    }

    fn bollinger(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [series, length, width] = self.arity("bollinger", arguments, offset)?;
        let input = self.series_input("bollinger", series);
        let period = self.period(length, input.as_ref());
        let width = self.factor(width);
        Some(Composite::Bollinger {
            input: input?,
            period: period?,
            width: width?,
        })
    }

    fn supertrend(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [bars, length, multiple] = self.arity("supertrend", arguments, offset)?;
        let feed = self.bars_input("supertrend", bars);
        let period = self.length(length);
        let multiple = self.factor(multiple);
        Some(Composite::Supertrend {
            feed: feed?,
            period: period?,
            multiple: multiple?,
        })
    }

    fn adx(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [bars, length] = self.arity("adx", arguments, offset)?;
        let feed = self.bars_input("adx", bars);
        let period = self.length(length);
        Some(Composite::Adx {
            feed: feed?,
            period: period?,
        })
    }

    fn stoch(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [bars, k_period, k_smooth, d_period] = self.arity("stoch", arguments, offset)?;
        let feed = self.bars_input("stoch", bars);
        let k_period = self.length(k_period);
        let k_smooth = self.length(k_smooth);
        let d_period = self.length(d_period);
        Some(Composite::Stoch {
            feed: feed?,
            k_period: k_period?,
            k_smooth: k_smooth?,
            d_period: d_period?,
        })
    }

    fn donchian(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [bars, length] = self.arity("donchian", arguments, offset)?;
        let feed = self.bars_input("donchian", bars);
        let period = self.length(length);
        Some(Composite::Donchian {
            feed: feed?,
            period: period?,
        })
    }

    fn pivot(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [series, kind] = self.arity("pivot", arguments, offset)?;
        let source = self.source(series);
        let text = self.text_argument(kind);
        let (source, text) = (self.fixed_series(source?, series.offset)?, text?);
        let kind = match text.as_str() {
            "classic" => PivotKind::Classic,
            "camarilla" => PivotKind::Camarilla,
            "fibonacci" => PivotKind::Fibonacci,
            _ => {
                let message = "expected \"classic\", \"camarilla\" or \"fibonacci\"";
                return self.refuse_type(kind.offset, message);
            }
        };
        self.previous_days.insert(source);
        Some(Composite::Pivot { source, kind })
    }

    fn opening_range(&mut self, arguments: &[Expr], offset: usize) -> Option<Composite> {
        let [series, start, end] = self.arity("opening_range", arguments, offset)?;
        let input = self.series_input("opening_range", series);
        let from = self.time_argument(start);
        let to = self.time_argument(end);
        let (input, from, to) = (input?, from?, to?);
        if input.clock != Clock::Second {
            return self.refuse_input(series.offset, "opening_range reads a series of seconds");
        }
        if from >= to {
            return self.refuse_input(start.offset, "opening_range's start is before its end");
        }
        Some(Composite::OpeningRange {
            input,
            start: from,
            end: to,
        })
    }

    pub(super) fn composite(
        &mut self,
        name: &str,
        arguments: &[Expr],
        offset: usize,
    ) -> Option<Composite> {
        match name {
            "macd" => self.macd(arguments, offset),
            "bollinger" => self.bollinger(arguments, offset),
            "supertrend" => self.supertrend(arguments, offset),
            "adx" => self.adx(arguments, offset),
            "stoch" => self.stoch(arguments, offset),
            "donchian" => self.donchian(arguments, offset),
            "pivot" => self.pivot(arguments, offset),
            "opening_range" => self.opening_range(arguments, offset),
            "spike" => self.spike(arguments, offset),
            _ => self.refuse_type(offset, format!("nothing is named {name}")),
        }
    }

    fn select(&mut self, composite: Composite, field: &str) -> Option<Scalar> {
        match composite {
            Composite::Macd {
                input,
                fast,
                slow,
                signal,
            } => {
                let (part, known_from) = macd_part(field, slow, signal)?;
                let state = Indicator::Macd(Macd::new(fast, slow, signal, part));
                Some(self.indicator_on(&input, state, known_from))
            }
            Composite::Bollinger {
                input,
                period,
                width,
            } => {
                let state = Bollinger::new(period, width, band_of(field)?);
                Some(self.indicator_on(&input, Indicator::Bollinger(state), period))
            }
            Composite::Supertrend {
                feed,
                period,
                multiple,
            } => {
                let part = supertrend_part(field)?;
                let state = BarIndicator::Supertrend(Supertrend::new(period, multiple, part));
                Some(self.bar_indicator(feed, state, period + 1))
            }
            Composite::Adx { feed, period } => {
                let (part, known_from) = adx_part(field, period)?;
                let state = BarIndicator::Adx(Adx::new(period, part));
                Some(self.bar_indicator(feed, state, known_from))
            }
            Composite::Stoch {
                feed,
                k_period,
                k_smooth,
                d_period,
            } => {
                let state = Stoch::new(k_period, k_smooth, d_period, stoch_part(field)?);
                let known_from = k_period + k_smooth + d_period - 2;
                Some(self.bar_indicator(feed, BarIndicator::Stoch(state), known_from))
            }
            Composite::Donchian { feed, period } => {
                let state = BarIndicator::Donchian(Donchian::new(period, band_of(field)?));
                Some(self.bar_indicator(feed, state, period))
            }
            Composite::Pivot { source, kind } => {
                let op = Op::Pivot(source, kind, level_of(field)?);
                Some(self.push(op, Clock::Second, ValueType::Number, 1))
            }
            Composite::OpeningRange { input, start, end } => {
                let state = OpeningRange::new(start, end, range_part(field)?);
                let op = Op::OpeningRange(input.slot, state);
                Some(self.push(op, Clock::Second, ValueType::Number, 1))
            }
            Composite::Spike { input, rule } => {
                let op = Op::Spike(input.slot, Spike::new(rule, spike_part(field)?));
                Some(self.push(op, Clock::Second, ValueType::Number, 1))
            }
        }
    }

    pub(super) fn composite_field(
        &mut self,
        composite: Composite,
        lag: usize,
        field: &str,
        offset: usize,
    ) -> Option<Scalar> {
        let name = composite.name();
        let Some(scalar) = self.select(composite, field) else {
            return self.refuse_type(offset, format!("{name} has no .{field}"));
        };
        Some(self.lagged(scalar, lag))
    }
}

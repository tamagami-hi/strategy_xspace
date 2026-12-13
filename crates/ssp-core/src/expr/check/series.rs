use super::literals::paise_of;
use super::ohlc::OnCandles;
use super::{Checker, Scalar, Typed};
use crate::expr::ast::{Expr, Kind};
use crate::expr::env::ParamValue;
use crate::expr::market::{
    FutureSlot, Greek, LegField, OptionRef, PriceField, QuantityField, Side, Source, Strike,
};
use crate::expr::op::{BarPart, Clock, Op};
use crate::expr::program::{BarFeed, ExtraColumn, FeedKind, SeriesUse, Timeframe};
use crate::expr::value::{Value, ValueType};

fn timeframe_of(text: &str) -> Option<Timeframe> {
    match text {
        "1m" => Some(Timeframe::Minutes(1)),
        "3m" => Some(Timeframe::Minutes(3)),
        "5m" => Some(Timeframe::Minutes(5)),
        "10m" => Some(Timeframe::Minutes(10)),
        "15m" => Some(Timeframe::Minutes(15)),
        "30m" => Some(Timeframe::Minutes(30)),
        "60m" => Some(Timeframe::Minutes(60)),
        "1d" => Some(Timeframe::Day),
        _ => None,
    }
}

pub(super) fn strike_of(text: &str) -> Option<Strike> {
    if text == "atm" {
        return Some(Strike::Atm(0));
    }
    if let Some(rupees) = text.strip_prefix("strike:") {
        return paise_of(rupees)
            .filter(|paise| *paise > 0)
            .map(Strike::Exact);
    }
    let count = |digits: &str| {
        digits
            .parse::<i32>()
            .ok()
            .filter(|_| digits.starts_with(|c: char| c.is_ascii_digit()))
    };
    let offset = text.strip_prefix("atm")?;
    match offset.split_at_checked(1)? {
        ("+", digits) => count(digits).map(Strike::Atm),
        ("-", digits) => count(digits).map(|listed| Strike::Atm(-listed)),
        _ => None,
    }
}

impl Checker<'_> {
    pub(super) fn read(&mut self, op: Op, ty: ValueType) -> Scalar {
        self.uses.insert(SeriesUse::Seconds);
        self.push(op, Clock::Second, ty, 1)
    }

    pub(super) fn name(&mut self, name: &str, offset: usize) -> Option<Scalar> {
        match name {
            "spot" => {
                self.sources.insert(Source::Spot);
                Some(self.read(Op::Price(Source::Spot, PriceField::Ltp), ValueType::Price))
            }
            "vix" => {
                self.vix_origins.insert(None);
                Some(self.read(Op::Vix(None), ValueType::Number))
            }
            "combined_premium" => Some(self.read(Op::CombinedPremium, ValueType::Price)),
            "mtm" => Some(self.read(Op::Mtm, ValueType::Price)),
            "atm_iv" => self.atm_iv(),
            "time" => Some(self.push(Op::Time, Clock::Scalar, ValueType::Time, 0)),
            "dte" => Some(self.push(Op::Dte, Clock::Scalar, ValueType::Number, 0)),
            "weekday" => Some(self.push(Op::Weekday, Clock::Scalar, ValueType::Text, 0)),
            _ => self.refuse_type(offset, format!("nothing is named {name}")),
        }
    }

    pub(super) fn constant_of(&self, scalar: &Scalar) -> Option<&Value> {
        match &self.slots[scalar.slot].op {
            Op::Constant(value) => Some(value),
            _ => None,
        }
    }

    pub(super) fn text_argument(&mut self, expr: &Expr) -> Option<String> {
        let scalar = self.value(expr)?;
        match self.constant_of(&scalar) {
            Some(Value::Text(text)) => Some(text.clone()),
            _ => self.refuse_type(expr.offset, "expected a string"),
        }
    }

    pub(super) fn arity<'a, const N: usize>(
        &mut self,
        name: &str,
        arguments: &'a [Expr],
        offset: usize,
    ) -> Option<&'a [Expr; N]> {
        let exact = arguments.try_into().ok();
        if exact.is_none() {
            self.refuse_type(offset, format!("{name} takes {N} argument(s)"))?;
        }
        exact
    }

    fn future(&mut self, arguments: &[Expr], offset: usize) -> Option<Source> {
        let [slot] = self.arity("future", arguments, offset)?;
        self.candles_refuse(offset, OnCandles::FirstPart)?;
        let text = self.text_argument(slot)?;
        match text.as_str() {
            "current" => Some(Source::Future(FutureSlot::Current)),
            "mid" => Some(Source::Future(FutureSlot::Mid)),
            "far" => Some(Source::Future(FutureSlot::Far)),
            _ => self.refuse_type(slot.offset, "expected \"current\", \"mid\" or \"far\""),
        }
    }

    fn option(&mut self, arguments: &[Expr], offset: usize) -> Option<Source> {
        let [reference, side] = self.arity("option", arguments, offset)?;
        let strike = self.text_argument(reference);
        let chosen = self.text_argument(side);
        let strike = strike_of(&strike?);
        let side_of = match chosen?.as_str() {
            "CE" => Some(Side::Call),
            "PE" => Some(Side::Put),
            _ => None,
        };
        let Some(strike) = strike else {
            let message = "expected \"atm\", \"atm+N\", \"atm-N\" or \"strike:<rupees>\"";
            return self.refuse_type(reference.offset, message);
        };
        let Some(side) = side_of else {
            return self.refuse_type(side.offset, "expected \"CE\" or \"PE\"");
        };
        Some(Source::Option(OptionRef { strike, side }))
    }

    pub(super) fn source(&mut self, expr: &Expr) -> Option<Source> {
        let source = match &expr.kind {
            Kind::Name(name) if name == "spot" => Some(Source::Spot),
            Kind::Call(name, arguments) if name == "future" => self.future(arguments, expr.offset),
            Kind::Call(name, arguments) if name == "option" => self.option(arguments, expr.offset),
            Kind::Call(name, _) if name == "straddle" => {
                let message = "a straddle is two contracts: expected spot, future(…) or option(…)";
                self.refuse_type(expr.offset, message)
            }
            _ => self.refuse_type(expr.offset, "expected spot, future(…) or option(…)"),
        }?;
        self.sources.insert(source);
        Some(source)
    }

    fn bar_source(&mut self, name: &str, expr: &Expr) -> Option<Source> {
        let Kind::Call(called, arguments) = &expr.kind else {
            return self.source(expr);
        };
        if called != "straddle" {
            return self.source(expr);
        }
        if name != "bar" {
            let message = "a broker has no candles of a straddle: use bar(straddle(…), …)";
            return self.refuse_type(expr.offset, message);
        }
        let chosen = self.straddle_ref(arguments, expr.offset)?;
        let source = Source::Straddle(chosen);
        self.sources.insert(source);
        Some(source)
    }

    pub(super) fn fixed_series(&mut self, source: Source, offset: usize) -> Option<Source> {
        match source {
            Source::Option(OptionRef {
                strike: Strike::Atm(_),
                ..
            }) => {
                let message = "bars need one contract: a relative strike moves every second";
                self.refuse_type(offset, message)
            }
            fixed => Some(fixed),
        }
    }

    fn feed(&mut self, source: Source, timeframe: Timeframe, kind: FeedKind) -> usize {
        self.uses.insert(match kind {
            FeedKind::Derived => SeriesUse::DerivedBars(timeframe),
            FeedKind::Candle => SeriesUse::BrokerCandles(timeframe),
        });
        let known = self.feeds.iter().position(|feed| {
            feed.source == source && feed.timeframe == timeframe && feed.kind == kind
        });
        known.unwrap_or_else(|| {
            self.feeds.push(BarFeed {
                source,
                timeframe,
                kind,
                samples: 1,
            });
            self.feeds.len() - 1
        })
    }

    fn bars(&mut self, name: &str, arguments: &[Expr], offset: usize) -> Option<Typed> {
        let [series, timeframe] = self.arity(name, arguments, offset)?;
        if name == "candles" {
            self.candles_refuse(offset, OnCandles::FirstPart)?;
        }
        let source = self.bar_source(name, series);
        let text = self.text_argument(timeframe);
        let (source, text) = (self.fixed_series(source?, series.offset)?, text?);
        let Some(span) = timeframe_of(&text) else {
            let message = "expected one of 1m 3m 5m 10m 15m 30m 60m 1d";
            return self.refuse_type(timeframe.offset, message);
        };
        let kind = match name {
            "bar" => FeedKind::Derived,
            _ => FeedKind::Candle,
        };
        if kind == FeedKind::Derived {
            self.bar_on_candles(offset, &text, span)?;
        }
        Some(Typed::Bars {
            feed: self.feed(source, span, kind),
            lag: 0,
        })
    }

    fn param(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [name] = self.arity("param", arguments, offset)?;
        let name = self.text_argument(name)?;
        let env = self.env;
        let found = env.parameters.iter().find(|param| param.name == name);
        let Some(param) = found else {
            return self.refuse_type(offset, format!("no parameter is named {name}"));
        };
        match &param.value {
            ParamValue::Number(text) => self.number_literal(text, offset),
            ParamValue::Percentage(text) => {
                let mut scalar = self.number_literal(text, offset)?;
                scalar.literal = None;
                Some(scalar)
            }
            ParamValue::Time(seconds) => {
                Some(self.constant(Value::Time(*seconds), ValueType::Time))
            }
            ParamValue::Duration(seconds) => {
                self.whole_frames(offset, *seconds)?;
                Some(self.constant(Value::Duration(*seconds), ValueType::Duration))
            }
            ParamValue::Text(text) => {
                Some(self.constant(Value::Text(text.clone()), ValueType::Text))
            }
        }
    }

    fn leg(&mut self, arguments: &[Expr], offset: usize) -> Option<Typed> {
        let [id] = self.arity("leg", arguments, offset)?;
        let id = self.text_argument(id)?;
        if !self.env.leg_ids.contains(&id) {
            return self.refuse_type(offset, format!("no leg has the id {id}"));
        }
        Some(Typed::Leg { id, lag: 0 })
    }

    pub(super) fn call(&mut self, name: &str, arguments: &[Expr], offset: usize) -> Option<Typed> {
        match name {
            "future" => {
                let source = self.future(arguments, offset)?;
                self.named_sources.insert(source);
                Some(Typed::Contract { source, lag: 0 })
            }
            "option" => {
                let source = self.option(arguments, offset)?;
                self.named_sources.insert(source);
                Some(Typed::Contract { source, lag: 0 })
            }
            "bar" | "candles" => self.bars(name, arguments, offset),
            "straddle" => self.straddle(arguments, offset).map(Typed::Value),
            "straddle_vwap" => self.straddle_vwap(arguments, offset).map(Typed::Value),
            "leg" => self.leg(arguments, offset),
            "param" => self.param(arguments, offset).map(Typed::Value),
            "first_known" => self.first_known(arguments, offset).map(Typed::Value),
            "vix" => {
                let [origin] = self.arity("vix", arguments, offset)?;
                let origin = self.text_argument(origin)?;
                self.vix_origins.insert(Some(origin.clone()));
                Some(Typed::Value(
                    self.read(Op::Vix(Some(origin)), ValueType::Number),
                ))
            }
            _ => self.indicator(name, arguments, offset),
        }
    }

    fn column(&mut self, source: Source, field: QuantityField, offset: usize) -> Option<Scalar> {
        self.candles_refuse(offset, OnCandles::NoOpenInterest)?;
        self.columns.insert(match field {
            QuantityField::Oi => ExtraColumn::Oi,
            QuantityField::Volume => ExtraColumn::Volume,
        });
        Some(self.read(Op::Quantity(source, field), ValueType::Number))
    }

    pub(super) fn contract_field(
        &mut self,
        source: Source,
        lag: usize,
        field: &str,
        offset: usize,
    ) -> Option<Scalar> {
        let price = ValueType::Price;
        let number = ValueType::Number;
        let scalar = match (field, source) {
            ("ltp", _) => self.read(Op::Price(source, PriceField::Ltp), price),
            ("oi", _) => self.column(source, QuantityField::Oi, offset)?,
            ("volume", _) => self.column(source, QuantityField::Volume, offset)?,
            ("bid", _) => {
                self.candles_refuse(offset, OnCandles::NoQuote)?;
                self.read(Op::Price(source, PriceField::Bid), price)
            }
            ("ask", _) => {
                self.candles_refuse(offset, OnCandles::NoQuote)?;
                self.read(Op::Price(source, PriceField::Ask), price)
            }
            ("mid", Source::Option(_)) => {
                self.candles_refuse(offset, OnCandles::NoQuote)?;
                self.read(Op::Mid(source), price)
            }
            ("iv", Source::Option(option)) => {
                self.candles_refuse(offset, OnCandles::OptionGreek)?;
                self.read(Op::Greek(option, Greek::Iv), number)
            }
            ("delta", Source::Option(option)) => {
                self.candles_refuse(offset, OnCandles::OptionGreek)?;
                self.read(Op::Greek(option, Greek::Delta), number)
            }
            _ => return self.refuse_type(offset, format!("this series has no .{field}")),
        };
        Some(self.lagged(scalar, lag))
    }

    fn bar_field(&mut self, feed: usize, lag: usize, field: &str, offset: usize) -> Option<Scalar> {
        let part = match field {
            "open" => BarPart::Open,
            "high" => BarPart::High,
            "low" => BarPart::Low,
            "close" => BarPart::Close,
            "volume" => BarPart::Volume,
            _ => return self.refuse_type(offset, format!("a bar has no .{field}")),
        };
        let ty = if part == BarPart::Volume {
            self.candles_refuse(offset, OnCandles::NoOpenInterest)?;
            if !matches!(self.feeds[feed].source, Source::Straddle(_)) {
                self.columns.insert(ExtraColumn::Volume);
            }
            ValueType::Number
        } else {
            ValueType::Price
        };
        let scalar = self.push(Op::BarField(part), Clock::Feed(feed), ty, 1);
        Some(self.lagged(scalar, lag))
    }

    fn leg_field(&mut self, id: String, lag: usize, field: &str, offset: usize) -> Option<Scalar> {
        let part = match field {
            "premium" => LegField::Premium,
            "pnl" => LegField::Pnl,
            _ => return self.refuse_type(offset, format!("a leg has no .{field}")),
        };
        let scalar = self.read(Op::Leg(id, part), ValueType::Price);
        Some(self.lagged(scalar, lag))
    }

    pub(super) fn field(&mut self, base: Typed, field: &str, offset: usize) -> Option<Scalar> {
        match base {
            Typed::Contract { source, lag } => self.contract_field(source, lag, field, offset),
            Typed::Bars { feed, lag } => self.bar_field(feed, lag, field, offset),
            Typed::Leg { id, lag } => self.leg_field(id, lag, field, offset),
            Typed::Composite { composite, lag } => {
                self.composite_field(composite, lag, field, offset)
            }
            Typed::Value(_) => self.refuse_type(offset, format!("this value has no .{field}")),
        }
    }
}

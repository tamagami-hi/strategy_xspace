use super::series::strike_of;
use super::{Checker, Scalar};
use crate::expr::ast::Expr;
use crate::expr::indicators::{Ago, Extreme, Lookback, Reach};
use crate::expr::market::{OptionRef, Side, Source, StraddleRef, Strike};
use crate::expr::op::{Clock, Op};
use crate::expr::program::Timeframe;
use crate::expr::value::ValueType;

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

    pub(super) fn straddle(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        let [reference] = self.arity("straddle", arguments, offset)?;
        let text = self.text_argument(reference)?;
        let chosen = match text.as_str() {
            "min" => Some(StraddleRef::Cheapest),
            other => strike_of(other).map(StraddleRef::At),
        };
        let Some(chosen) = chosen else {
            let message = "expected \"atm\", \"atm+N\", \"atm-N\", \"strike:<rupees>\" or \"min\"";
            return self.refuse_type(reference.offset, message);
        };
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
}

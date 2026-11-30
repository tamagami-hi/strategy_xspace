mod composite;
mod indicators;
mod literals;
mod named;
mod series;

use super::ast::{Arith, Comparison, Direction, Expr, Kind, Logic};
use super::env::Env;
use super::error::ExprError;
use super::market::{Source, Strike};
use super::op::{Clock, Cross, Lag, Op, Slot};
use super::program::{BarFeed, ExtraColumn, Program, SeriesUse};
use super::value::{Value, ValueType};
use composite::Composite;
use literals::{Literal, paise_of};
use std::collections::{BTreeSet, VecDeque};

const NOT_RUPEES: &str = "these numbers do not come to rupees of at most 2 decimal places";

#[derive(Debug, Clone)]
pub(super) struct Scalar {
    slot: usize,
    ty: ValueType,
    clock: Clock,
    needs: usize,
    literal: Option<Literal>,
}

impl Scalar {
    fn is_numeric(&self) -> bool {
        matches!(self.ty, ValueType::Price | ValueType::Number)
    }
}

enum Typed {
    Value(Scalar),
    Contract { source: Source, lag: usize },
    Bars { feed: usize, lag: usize },
    Leg { id: String, lag: usize },
    Composite { composite: Composite, lag: usize },
}

struct Checker<'e> {
    env: &'e Env,
    slots: Vec<Slot>,
    feeds: Vec<BarFeed>,
    uses: BTreeSet<SeriesUse>,
    columns: BTreeSet<ExtraColumn>,
    previous_days: BTreeSet<Source>,
    sources: BTreeSet<Source>,
    named_sources: BTreeSet<Source>,
    vix_origins: BTreeSet<Option<String>>,
    straddle_vwaps: BTreeSet<Strike>,
    errors: Vec<ExprError>,
}

pub(super) fn check(expr: &Expr, env: &Env) -> Result<Program, Vec<ExprError>> {
    let mut checker = Checker {
        env,
        slots: Vec::new(),
        feeds: Vec::new(),
        uses: BTreeSet::new(),
        columns: BTreeSet::new(),
        previous_days: BTreeSet::new(),
        sources: BTreeSet::new(),
        named_sources: BTreeSet::new(),
        vix_origins: BTreeSet::new(),
        straddle_vwaps: BTreeSet::new(),
        errors: Vec::new(),
    };
    let root = checker.value(expr);
    let Some(root) = root.filter(|_| checker.errors.is_empty()) else {
        return Err(checker.errors);
    };
    Ok(Program {
        slots: checker.slots,
        root: root.slot,
        result: root.ty,
        uses: checker.uses.into_iter().collect(),
        columns: checker.columns.into_iter().collect(),
        feeds: checker.feeds,
        previous_days: checker.previous_days.into_iter().collect(),
        sources: checker.sources.into_iter().collect(),
        named_sources: checker.named_sources.into_iter().collect(),
        vix_origins: checker.vix_origins.into_iter().collect(),
        straddle_vwaps: checker.straddle_vwaps.into_iter().collect(),
    })
}

impl Checker<'_> {
    fn refuse<T>(&mut self, error: ExprError) -> Option<T> {
        self.errors.push(error);
        None
    }

    fn refuse_type<T>(&mut self, offset: usize, message: impl Into<String>) -> Option<T> {
        self.refuse(ExprError::of_type(offset, message))
    }

    fn push(&mut self, op: Op, clock: Clock, ty: ValueType, needs: usize) -> Scalar {
        if let Clock::Feed(feed) = clock {
            self.feeds[feed].samples = self.feeds[feed].samples.max(needs);
        }
        self.slots.push(Slot { op, clock });
        Scalar {
            slot: self.slots.len() - 1,
            ty,
            clock,
            needs,
            literal: None,
        }
    }

    fn constant(&mut self, value: Value, ty: ValueType) -> Scalar {
        self.push(Op::Constant(value), Clock::Constant, ty, 0)
    }

    fn derived(&mut self, op: Op, ty: ValueType, inputs: &[&Scalar]) -> Scalar {
        let clock = inputs
            .iter()
            .fold(Clock::Constant, |clock, input| clock.join(input.clock));
        let needs = inputs.iter().map(|input| input.needs).max().unwrap_or(0);
        self.push(op, clock, ty, needs)
    }

    fn lagged(&mut self, input: Scalar, samples: usize) -> Scalar {
        if samples == 0 {
            return input;
        }
        let op = Op::Lag(Lag {
            input: input.slot,
            samples,
            history: VecDeque::new(),
        });
        self.push(op, input.clock, input.ty, input.needs + samples)
    }

    fn value(&mut self, expr: &Expr) -> Option<Scalar> {
        let typed = self.check(expr)?;
        self.as_value(typed, expr.offset)
    }

    fn as_value(&mut self, typed: Typed, offset: usize) -> Option<Scalar> {
        match typed {
            Typed::Value(scalar) => Some(scalar),
            Typed::Contract { source, lag } => self.contract_field(source, lag, "ltp", offset),
            Typed::Bars { .. } => self.refuse_type(
                offset,
                "a bar series needs .open .high .low .close or .volume",
            ),
            Typed::Leg { .. } => self.refuse_type(offset, "a leg needs .premium or .pnl"),
            Typed::Composite { composite, .. } => {
                self.refuse_type(offset, format!("{} needs a field", composite.name()))
            }
        }
    }

    fn boolean(&mut self, expr: &Expr) -> Option<Scalar> {
        let scalar = self.value(expr)?;
        if scalar.ty == ValueType::Bool {
            return Some(scalar);
        }
        self.refuse_type(expr.offset, "expected a condition")
    }

    fn rupees(&mut self, scalar: Scalar, offset: usize) -> Option<Scalar> {
        let text = match scalar
            .literal
            .as_ref()
            .filter(|_| scalar.ty == ValueType::Number)
        {
            None => return Some(scalar),
            Some(Literal::Inexact) => return self.refuse_type(offset, NOT_RUPEES),
            Some(Literal::Written(text) | Literal::Worked(text)) => text.as_str(),
        };
        let Some(paise) = paise_of(text) else {
            let message = format!("{text} is not rupees of at most 2 decimal places");
            return self.refuse_type(offset, message);
        };
        Some(self.constant(Value::Price(paise), ValueType::Price))
    }

    fn operands(&mut self, left: &Expr, right: &Expr) -> Option<(Scalar, Scalar)> {
        let first = self.value(left);
        let second = self.value(right);
        let (first, second) = (first?, second?);
        let first = if second.ty == ValueType::Price {
            self.rupees(first, left.offset)?
        } else {
            first
        };
        let second = if first.ty == ValueType::Price {
            self.rupees(second, right.offset)?
        } else {
            second
        };
        Some((first, second))
    }

    fn arithmetic(
        &mut self,
        op: Arith,
        left: &Expr,
        right: &Expr,
        offset: usize,
    ) -> Option<Scalar> {
        let additive = matches!(op, Arith::Add | Arith::Subtract);
        let (first, second) = if additive {
            self.operands(left, right)?
        } else {
            let first = self.value(left);
            let second = self.value(right);
            (first?, second?)
        };
        if !first.is_numeric() || !second.is_numeric() {
            return self.refuse_type(offset, "arithmetic needs prices or numbers");
        }
        let literal = literals::joined(op, &first, &second);
        if let Some(Literal::Worked(text)) = &literal {
            return self.worked_literal(text, offset);
        }
        let exact = additive && first.ty == ValueType::Price && second.ty == ValueType::Price;
        let ty = if exact {
            ValueType::Price
        } else {
            ValueType::Number
        };
        let operation = Op::Arith(op, first.slot, second.slot);
        let mut scalar = self.derived(operation, ty, &[&first, &second]);
        scalar.literal = literal;
        Some(scalar)
    }

    fn comparison(
        &mut self,
        op: Comparison,
        left: &Expr,
        right: &Expr,
        offset: usize,
    ) -> Option<Scalar> {
        let (first, second) = self.operands(left, right)?;
        let same = first.ty == second.ty;
        let ordered = first.is_numeric() && second.is_numeric()
            || same && matches!(first.ty, ValueType::Time | ValueType::Duration);
        let equal = same && matches!(first.ty, ValueType::Bool | ValueType::Text);
        let equality = matches!(op, Comparison::Equal | Comparison::NotEqual);
        if !ordered && !(equal && equality) {
            return self.refuse_type(offset, "these two values cannot be compared");
        }
        let op = Op::Compare(op, first.slot, second.slot);
        Some(self.derived(op, ValueType::Bool, &[&first, &second]))
    }

    fn crosses(
        &mut self,
        direction: Direction,
        left: &Expr,
        right: &Expr,
        offset: usize,
    ) -> Option<Scalar> {
        let (first, second) = self.operands(left, right)?;
        let series = first.clock.is_series() || second.clock.is_series();
        if !first.is_numeric() || !second.is_numeric() || !series {
            return self.refuse_type(offset, "a crossing needs a series of prices or numbers");
        }
        let op = Op::Crosses(Cross {
            direction,
            left: first.slot,
            right: second.slot,
            previous: None,
        });
        let needs = first.needs.max(second.needs);
        Some(self.push(op, Clock::Second, ValueType::Bool, needs))
    }

    fn logic(&mut self, op: Logic, left: &Expr, right: &Expr) -> Option<Scalar> {
        let first = self.boolean(left);
        let second = self.boolean(right);
        let (first, second) = (first?, second?);
        let op = Op::Logic(op, first.slot, second.slot);
        Some(self.derived(op, ValueType::Bool, &[&first, &second]))
    }

    fn negate(&mut self, inner: &Expr, offset: usize) -> Option<Scalar> {
        let input = self.value(inner)?;
        if !input.is_numeric() {
            return self.refuse_type(offset, "only a price or a number can be negated");
        }
        let literal = input.negated_literal();
        let mut scalar = self.derived(Op::Negate(input.slot), input.ty, &[&input]);
        scalar.literal = literal;
        Some(scalar)
    }

    fn index(&mut self, base: &Expr, samples: usize, offset: usize) -> Option<Typed> {
        match self.check(base)? {
            Typed::Value(scalar) if scalar.clock.is_series() && scalar.is_numeric() => {
                Some(Typed::Value(self.lagged(scalar, samples)))
            }
            Typed::Value(_) => {
                self.refuse_type(offset, "only a series of prices or numbers has samples")
            }
            Typed::Contract { source, lag } => Some(Typed::Contract {
                source,
                lag: lag + samples,
            }),
            Typed::Bars { feed, lag } => Some(Typed::Bars {
                feed,
                lag: lag + samples,
            }),
            Typed::Leg { id, lag } => Some(Typed::Leg {
                id,
                lag: lag + samples,
            }),
            Typed::Composite { composite, lag } => Some(Typed::Composite {
                composite,
                lag: lag + samples,
            }),
        }
    }

    fn check(&mut self, expr: &Expr) -> Option<Typed> {
        let offset = expr.offset;
        let scalar = match &expr.kind {
            Kind::Number(text) => self.number_literal(text, offset)?,
            Kind::Time(seconds) => self.constant(Value::Time(*seconds), ValueType::Time),
            Kind::Duration(seconds) => {
                self.constant(Value::Duration(*seconds), ValueType::Duration)
            }
            Kind::Text(text) => self.constant(Value::Text(text.clone()), ValueType::Text),
            Kind::Bool(known) => self.constant(Value::Bool(*known), ValueType::Bool),
            Kind::Name(name) => self.name(name, offset)?,
            Kind::Call(name, arguments) => return self.call(name, arguments, offset),
            Kind::Index(base, samples) => return self.index(base, *samples, offset),
            Kind::Field(base, name) => {
                let base = self.check(base)?;
                self.field(base, name, offset)?
            }
            Kind::Negate(inner) => self.negate(inner, offset)?,
            Kind::Not(inner) => {
                let input = self.boolean(inner)?;
                self.derived(Op::Not(input.slot), ValueType::Bool, &[&input])
            }
            Kind::Logic(op, left, right) => self.logic(*op, left, right)?,
            Kind::Arith(op, left, right) => self.arithmetic(*op, left, right, offset)?,
            Kind::Compare(op, left, right) => self.comparison(*op, left, right, offset)?,
            Kind::Crosses(direction, left, right) => {
                self.crosses(*direction, left, right, offset)?
            }
        };
        Some(Typed::Value(scalar))
    }
}

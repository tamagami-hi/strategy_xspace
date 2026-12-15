use super::anchor::{Part, Span, crossing_of, relation_of};
use super::{Checker, Scalar};
use crate::expr::ast::{Comparison, Direction, Expr};
use crate::expr::op::{Clock, Cross, Op};
use crate::expr::program::Timeframe;
use crate::expr::value::ValueType;

impl Checker<'_> {
    fn spans(left: (&Expr, &Scalar), right: (&Expr, &Scalar)) -> (Span, Span) {
        let span = |(expr, scalar): (&Expr, &Scalar)| Span {
            slot: scalar.slot,
            ty: scalar.ty,
            start: expr.offset,
            end: expr.end,
        };
        (span(left), span(right))
    }

    pub(super) fn comparison(
        &mut self,
        op: Comparison,
        left: &Expr,
        right: &Expr,
        whole: &Expr,
    ) -> Option<Scalar> {
        let offset = whole.offset;
        let (first, second) = self.operands(left, right)?;
        let same = first.ty == second.ty;
        let ordered = first.is_numeric() && second.is_numeric()
            || same && matches!(first.ty, ValueType::Time | ValueType::Duration);
        let equal = same && matches!(first.ty, ValueType::Bool | ValueType::Text);
        let equality = matches!(op, Comparison::Equal | Comparison::NotEqual);
        if !ordered && !(equal && equality) {
            return self.refuse_type(offset, "these two values cannot be compared");
        }
        let relation = relation_of(op);
        let (left, right) = Self::spans((left, &first), (right, &second));
        let compare = Op::Compare(op, first.slot, second.slot);
        let scalar = self.derived(compare, ValueType::Bool, &[&first, &second]);
        self.parts.push(Part {
            relation,
            slot: scalar.slot,
            start: whole.offset,
            end: whole.end,
            left,
            right,
        });
        Some(scalar)
    }

    pub(super) fn crosses(
        &mut self,
        direction: Direction,
        left: &Expr,
        right: &Expr,
        whole: &Expr,
    ) -> Option<Scalar> {
        let offset = whole.offset;
        let (first, second) = self.operands(left, right)?;
        let series = first.clock.is_series() || second.clock.is_series();
        if !first.is_numeric() || !second.is_numeric() || !series {
            return self.refuse_type(offset, "a crossing needs a series of prices or numbers");
        }
        let cross = Cross::new(direction, first.slot, second.slot);
        let daily = |clock: Clock| match clock {
            Clock::Constant => true,
            Clock::Feed(feed) => self.feeds[feed].timeframe == Timeframe::Day,
            Clock::Scalar | Clock::Second => false,
        };
        let op = Op::Crosses(match daily(first.clock) && daily(second.clock) {
            true => cross.across_sessions(),
            false => cross,
        });
        let needs = first.needs.max(second.needs);
        let (left, right) = Self::spans((left, &first), (right, &second));
        let scalar = self.push(op, Clock::Second, ValueType::Bool, needs);
        self.parts.push(Part {
            relation: crossing_of(direction),
            slot: scalar.slot,
            start: whole.offset,
            end: whole.end,
            left,
            right,
        });
        Some(scalar)
    }
}

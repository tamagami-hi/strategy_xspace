use super::rungs::{Ladder, rungs_of};
use crate::expr::ast::{Arith, Comparison, Direction, Logic};
use crate::expr::compared::{Above, Anchor, Compared, Operand, OperandClock, Relation};
use crate::expr::indicators::{BarIndicator, Indicator};
use crate::expr::market::{Greek, LegField, OptionRef, PriceField, Source, StraddleRef, Strike};
use crate::expr::op::{BarPart, Clock, Op, Slot};
use crate::expr::program::BarFeed;
use crate::expr::value::ValueType;

#[derive(Debug, Clone, Copy)]
pub(super) struct Span {
    pub(super) slot: usize,
    pub(super) ty: ValueType,
    pub(super) start: usize,
    pub(super) end: usize,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Part {
    pub(super) relation: Relation,
    pub(super) slot: usize,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) left: Span,
    pub(super) right: Span,
}

pub(super) fn relation_of(op: Comparison) -> Relation {
    match op {
        Comparison::Less => Relation::Less,
        Comparison::LessEqual => Relation::LessEqual,
        Comparison::Greater => Relation::Greater,
        Comparison::GreaterEqual => Relation::GreaterEqual,
        Comparison::Equal => Relation::Equal,
        Comparison::NotEqual => Relation::NotEqual,
    }
}

pub(super) fn crossing_of(direction: Direction) -> Relation {
    match direction {
        Direction::Above => Relation::CrossesAbove,
        Direction::Below => Relation::CrossesBelow,
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Units {
    Constant,
    Anchored(Anchor),
    Unanchored,
}

fn fixed(option: &OptionRef) -> Option<OptionRef> {
    matches!(option.strike, Strike::Exact(_)).then_some(*option)
}

fn of_source(source: &Source) -> Option<Anchor> {
    match source {
        Source::Spot => Some(Anchor::Spot),
        Source::Future(slot) => Some(Anchor::Future(*slot)),
        Source::Option(option) => fixed(option).map(Anchor::Option),
        Source::Straddle(reference) => of_straddle(reference),
    }
}

fn of_straddle(reference: &StraddleRef) -> Option<Anchor> {
    match reference {
        StraddleRef::At(strike) => of_strike(strike),
        StraddleRef::Cheapest => None,
    }
}

fn of_strike(strike: &Strike) -> Option<Anchor> {
    match strike {
        Strike::Atm(0) => Some(Anchor::AtmStraddle),
        Strike::Exact(paise) => Some(Anchor::Straddle(*paise)),
        Strike::Atm(_) => None,
    }
}

fn of_read(op: &Op) -> Option<Anchor> {
    match op {
        Op::Price(source, _) | Op::Mid(source) => of_source(source),
        Op::Greek(option, Greek::Iv) => fixed(option).map(Anchor::OptionIv),
        Op::Straddle(reference) => of_straddle(reference),
        Op::StraddleVwap(strike) => of_strike(strike),
        Op::AtmIv => Some(Anchor::AtmIv),
        Op::Vix(None) => Some(Anchor::Vix),
        Op::Leg(id, LegField::Premium) => Some(Anchor::Leg(id.clone())),
        Op::Mtm => Some(Anchor::Mtm),
        _ => None,
    }
}

fn is_level_indicator(indicator: &Indicator) -> bool {
    matches!(
        indicator,
        Indicator::Sma(_) | Indicator::Ema(_) | Indicator::Wma(_) | Indicator::Bollinger(_)
    )
}

fn is_level_bars(indicator: &BarIndicator) -> bool {
    match indicator {
        BarIndicator::Donchian(_) => true,
        BarIndicator::Supertrend(state) => state.is_line(),
        _ => false,
    }
}

fn shared(left: &Units, right: &Units) -> Units {
    use Units::{Anchored, Constant, Unanchored};
    match (left, right) {
        (Constant, Constant) => Constant,
        (Anchored(anchor), Constant) | (Constant, Anchored(anchor)) => Anchored(anchor.clone()),
        (Anchored(first), Anchored(second)) if first == second => Anchored(first.clone()),
        _ => Unanchored,
    }
}

fn joined(op: Arith, left: &Units, right: &Units) -> Units {
    use Units::{Anchored, Constant, Unanchored};
    match (op, left, right) {
        (Arith::Add | Arith::Subtract, ..) => shared(left, right),
        (_, Constant, Constant) => Constant,
        (Arith::Multiply, Anchored(anchor), Constant)
        | (Arith::Multiply, Constant, Anchored(anchor))
        | (Arith::Divide, Anchored(anchor), Constant) => Anchored(anchor.clone()),
        _ => Unanchored,
    }
}

fn first_known(inputs: &[usize], before: &[Units]) -> Units {
    let mut units = inputs.iter().map(|input| &before[*input]);
    let first = units.next().cloned().unwrap_or(Units::Unanchored);
    units.fold(first, |so_far, next| shared(&so_far, next))
}

fn units_of(slot: &Slot, before: &[Units], feeds: &[BarFeed]) -> Units {
    if slot.clock == Clock::Constant {
        return Units::Constant;
    }
    let feed_source = || match slot.clock {
        Clock::Feed(feed) => of_source(&feeds[feed].source),
        _ => None,
    };
    let anchored = match &slot.op {
        Op::Arith(op, left, right) => return joined(*op, &before[*left], &before[*right]),
        Op::Lag(lag) => return before[lag.input].clone(),
        Op::FirstKnown(inputs) => return first_known(inputs, before),
        Op::Lookback(input, _) | Op::OpeningRange(input, _) => return before[*input].clone(),
        Op::Memory(_, kept, _) => {
            return match &before[*kept] {
                Units::Constant => Units::Unanchored,
                units => units.clone(),
            };
        }
        Op::Indicator(input, indicator) if is_level_indicator(indicator) => {
            return before[*input].clone();
        }
        Op::BarField(part) if *part != BarPart::Volume => feed_source(),
        Op::BarIndicator(indicator) if is_level_bars(indicator) => feed_source(),
        Op::Vwap(_) => feed_source(),
        Op::Pivot(source, ..) => of_source(source),
        other => of_read(other),
    };
    anchored.map_or(Units::Unanchored, Units::Anchored)
}

fn is_own_read(op: &Op, anchor: &Anchor) -> bool {
    match (anchor, op) {
        (Anchor::Spot | Anchor::Future(_) | Anchor::Option(_), Op::Price(_, PriceField::Ltp))
        | (Anchor::AtmStraddle | Anchor::Straddle(_), Op::Straddle(_))
        | (Anchor::OptionIv(_), Op::Greek(..))
        | (Anchor::AtmIv, Op::AtmIv)
        | (Anchor::Vix, Op::Vix(_))
        | (Anchor::Leg(_), Op::Leg(..))
        | (Anchor::Mtm, Op::Mtm) => of_read(op).as_ref() == Some(anchor),
        _ => false,
    }
}

fn clock_of(clock: Clock) -> OperandClock {
    match clock {
        Clock::Constant => OperandClock::Constant,
        Clock::Scalar => OperandClock::Scalar,
        Clock::Second => OperandClock::Second,
        Clock::Feed(feed) => OperandClock::Bars(feed),
    }
}

struct Lister<'c> {
    chars: Vec<char>,
    slots: &'c [Slot],
    units: Vec<Units>,
    parts: &'c [Part],
    ladders: &'c [Ladder],
    found: Vec<Compared>,
}

impl Lister<'_> {
    fn cut(&self, start: usize, end: usize) -> String {
        let end = end.min(self.chars.len());
        self.chars[start.min(end)..end].iter().collect()
    }

    fn operand(&self, span: &Span) -> Operand {
        let slot = &self.slots[span.slot];
        let anchor = match &self.units[span.slot] {
            Units::Anchored(anchor) => Some(anchor.clone()),
            Units::Constant | Units::Unanchored => None,
        };
        let (rungs, rung_scale) = rungs_of(self.slots, self.ladders, span.slot, |start, end| {
            self.cut(start, end)
        });
        Operand {
            rungs,
            rung_scale,
            slot: span.slot,
            text: self.cut(span.start, span.end),
            ty: span.ty,
            clock: clock_of(slot.clock),
            is_anchor_read: anchor
                .as_ref()
                .is_some_and(|anchor| is_own_read(&slot.op, anchor)),
            anchor,
        }
    }

    fn walk(&mut self, index: usize, above: &[Above]) {
        let nested = |step: Above| [&[step][..], above].concat();
        match &self.slots[index].op {
            Op::Logic(logic, left, right) => {
                let (left, right) = (*left, *right);
                let (first, second) = match logic {
                    Logic::And => (Above::And(right), Above::And(left)),
                    Logic::Or => (Above::Or(right), Above::Or(left)),
                };
                self.walk(left, &nested(first));
                self.walk(right, &nested(second));
            }
            Op::Not(inner) => self.walk(*inner, &nested(Above::Not)),
            _ => {
                let Some(part) = self.parts.iter().find(|part| part.slot == index) else {
                    return;
                };
                let compared = Compared {
                    relation: part.relation,
                    slot: part.slot,
                    text: self.cut(part.start, part.end),
                    left: self.operand(&part.left),
                    right: self.operand(&part.right),
                    above: above.to_vec(),
                };
                self.found.push(compared);
            }
        }
    }
}

pub(super) fn comparisons(
    text: &str,
    slots: &[Slot],
    feeds: &[BarFeed],
    (parts, ladders): (&[Part], &[Ladder]),
    root: usize,
) -> Vec<Compared> {
    let mut units: Vec<Units> = Vec::with_capacity(slots.len());
    for slot in slots {
        let next = units_of(slot, &units, feeds);
        units.push(next);
    }
    let mut lister = Lister {
        chars: text.chars().collect(),
        slots,
        units,
        parts,
        ladders,
        found: Vec::new(),
    };
    lister.walk(root, &[]);
    lister.found
}

use super::anchor::Span;
use crate::expr::ast::Arith;
use crate::expr::compared::Rung;
use crate::expr::op::{Clock, Op, Slot};

const SECONDS_PER_MINUTE: u32 = 60;
const AVERAGES: [&str; 3] = ["ema(", "sma(", "wma("];

#[derive(Debug, Clone)]
pub(super) struct Ladder {
    pub(super) slot: usize,
    pub(super) arguments: Vec<Span>,
}

fn constant_of(slots: &[Slot], slot: usize) -> Option<f64> {
    match &slots[slot].op {
        Op::Constant(value) => value.number(),
        _ => None,
    }
}

fn is_ladder(slots: &[Slot], slot: usize) -> bool {
    matches!(slots[slot].op, Op::FirstKnown(_))
}

fn scaled(slots: &[Slot], slot: usize) -> Option<(usize, f64)> {
    match &slots[slot].op {
        Op::FirstKnown(_) => Some((slot, 1.0)),
        Op::Arith(Arith::Multiply, left, right) => {
            match (constant_of(slots, *left), constant_of(slots, *right)) {
                (Some(by), None) if is_ladder(slots, *right) => Some((*right, by)),
                (None, Some(by)) if is_ladder(slots, *left) => Some((*left, by)),
                _ => None,
            }
        }
        Op::Arith(Arith::Divide, left, right) => constant_of(slots, *right)
            .filter(|by| *by != 0.0 && is_ladder(slots, *left))
            .map(|by| (*left, 1.0 / by)),
        _ => None,
    }
}

pub(super) fn label_of(text: &str, clock: Clock) -> String {
    let average = AVERAGES.iter().any(|name| text.starts_with(name));
    let period = text
        .strip_suffix(')')
        .filter(|_| average)
        .and_then(|inner| inner.rsplit(',').next())
        .and_then(|last| last.trim().parse::<u32>().ok());
    match (period, clock) {
        (Some(seconds), Clock::Second) if seconds % SECONDS_PER_MINUTE == 0 => {
            format!("{} min", seconds / SECONDS_PER_MINUTE)
        }
        (Some(seconds), Clock::Second) => format!("{seconds} s"),
        _ => text.to_string(),
    }
}

pub(super) fn rungs_of(
    slots: &[Slot],
    ladders: &[Ladder],
    operand: usize,
    cut: impl Fn(usize, usize) -> String,
) -> (Vec<Rung>, f64) {
    let Some((ladder, scale)) = scaled(slots, operand) else {
        return (Vec::new(), 1.0);
    };
    let Some(found) = ladders.iter().find(|each| each.slot == ladder) else {
        return (Vec::new(), 1.0);
    };
    let rungs = found
        .arguments
        .iter()
        .map(|span| {
            let text = cut(span.start, span.end);
            Rung {
                slot: span.slot,
                label: label_of(&text, slots[span.slot].clock),
                text,
            }
        })
        .collect();
    (rungs, scale)
}

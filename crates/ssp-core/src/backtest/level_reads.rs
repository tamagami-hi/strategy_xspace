use crate::spec::in_force::{BookInForce, InForce, LegInForce};
use crate::spec::in_force_lines::{PartInForce, RangeInForce, Sample};
use crate::spec::levels::ONE;

pub(super) type LegRead = fn(&LegInForce) -> Option<i128>;
pub(super) type BookRead = fn(&BookInForce) -> Option<i128>;
pub(super) type RangeRead = fn(&RangeInForce) -> Option<i128>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Condition {
    Entry(usize),
    Exit { index: usize, side: Option<usize> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Truth {
    Holds,
    Live,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum StepRead {
    Leg(usize, LegRead),
    Book(BookRead),
    Hybrid(&'static str),
    Range(RangeRead),
    Part(Condition, usize, Truth),
    Chosen(Condition, usize, bool),
    Trigger,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum LineRead {
    Mtm,
    Operand(Condition, usize, bool),
    Rung(Condition, usize, bool, usize, f64),
    Combined,
}

fn part_of(found: &InForce, condition: Condition, part: usize) -> Option<&PartInForce> {
    let parts = match condition {
        Condition::Entry(side) => found.conditions.entries.get(side),
        Condition::Exit { index, .. } => found.conditions.exits.get(index),
    };
    parts?.get(part)
}

fn rungs_of(part: &PartInForce, left: bool) -> &[Sample] {
    if left {
        &part.left_rungs
    } else {
        &part.right_rungs
    }
}

fn truth(value: bool) -> i128 {
    i128::from(value)
}

impl StepRead {
    pub(super) fn of(self, found: &InForce) -> Option<i128> {
        let parts = |condition: Condition| match condition {
            Condition::Entry(side) => found.conditions.entries.get(side),
            Condition::Exit { index, .. } => found.conditions.exits.get(index),
        };
        match self {
            Self::Leg(index, field) => found.legs.get(index).and_then(field),
            Self::Book(field) => field(&found.book),
            Self::Hybrid(name) => {
                let mut stops = found.book.hybrid.iter();
                stops
                    .find(|(stop, _)| *stop == name)
                    .map(|(_, level)| *level)
            }
            Self::Range(field) => field(&found.range),
            Self::Part(condition, part, Truth::Holds) => {
                parts(condition)?.get(part)?.holds.map(truth)
            }
            Self::Part(condition, part, Truth::Live) => {
                parts(condition)?.get(part).map(|part| truth(part.live))
            }
            Self::Chosen(condition, part, left) => {
                let rungs = rungs_of(part_of(found, condition, part)?, left);
                let chosen = rungs.iter().position(|rung| rung.value.is_some())?;
                i128::try_from(chosen).ok().map(|chosen| chosen * ONE)
            }
            Self::Trigger => found
                .conditions
                .momentum
                .map(|(_, trigger)| i128::from(trigger) * ONE),
        }
    }
}

impl LineRead {
    pub(super) fn of(self, found: &InForce) -> Sample {
        let part = |condition: Condition, part: usize| part_of(found, condition, part);
        let known = |value: Option<f64>| Sample {
            value,
            sampled: true,
        };
        match self {
            Self::Mtm => known(found.book.mtm.map(|paise| paise as f64)),
            Self::Operand(condition, index, left) => part(condition, index)
                .map(|part| if left { part.left } else { part.right })
                .unwrap_or_default(),
            Self::Rung(condition, index, left, rung, scale) => part(condition, index)
                .and_then(|part| rungs_of(part, left).get(rung).copied())
                .map(|sample| Sample {
                    value: sample.value.map(|value| value * scale),
                    ..sample
                })
                .unwrap_or_default(),
            Self::Combined => known(
                found
                    .conditions
                    .momentum
                    .map(|(combined, _)| combined as f64),
            ),
        }
    }
}

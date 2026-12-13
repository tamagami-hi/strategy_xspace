use super::expressions::Condition;
use crate::candles::path_day::FrameGrid;
use crate::expr::{Above, Compared, Operand, OperandClock, Relation, Value};
use crate::sim::between::Between;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Reading {
    pub(super) truth: Option<bool>,
    pub(super) gap: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sampled {
    pub(super) second: u64,
    pub(super) whole: Option<bool>,
    pub(super) parts: Vec<Reading>,
}

#[derive(Debug)]
enum Tree {
    Part { index: usize, negated: bool },
    And(Box<Tree>, Box<Tree>),
    Or(Box<Tree>, Box<Tree>),
}

impl Tree {
    fn holds(&self, truths: &[bool]) -> bool {
        match self {
            Self::Part { index, negated } => truths[*index] != *negated,
            Self::And(left, right) => left.holds(truths) && right.holds(truths),
            Self::Or(left, right) => left.holds(truths) || right.holds(truths),
        }
    }
}

type Branch<'p> = (usize, &'p [Above]);

fn sibling(step: Above) -> Option<usize> {
    match step {
        Above::And(slot) | Above::Or(slot) => Some(slot),
        Above::Not => None,
    }
}

fn same_kind(first: Above, second: Above) -> bool {
    matches!(
        (first, second),
        (Above::And(_), Above::And(_)) | (Above::Or(_), Above::Or(_))
    )
}

fn grown(branches: &[Branch<'_>]) -> Option<Tree> {
    match branches {
        [(index, [])] => Some(Tree::Part {
            index: *index,
            negated: false,
        }),
        [(index, [Above::Not])] => Some(Tree::Part {
            index: *index,
            negated: true,
        }),
        [_] | [] => None,
        _ => joined(branches),
    }
}

fn joined(branches: &[Branch<'_>]) -> Option<Tree> {
    let kind = *branches.first()?.1.first()?;
    let mut sides: BTreeMap<usize, Vec<Branch<'_>>> = BTreeMap::new();
    for (index, path) in branches {
        let (step, rest) = path.split_first()?;
        if !same_kind(*step, kind) {
            return None;
        }
        sides
            .entry(sibling(*step)?)
            .or_default()
            .push((*index, rest));
    }
    let [left, right]: [Vec<Branch<'_>>; 2] =
        sides.into_values().collect::<Vec<_>>().try_into().ok()?;
    let (left, right) = (Box::new(grown(&left)?), Box::new(grown(&right)?));
    match kind {
        Above::And(_) => Some(Tree::And(left, right)),
        _ => Some(Tree::Or(left, right)),
    }
}

fn tree(parts: &[Compared]) -> Option<Tree> {
    let paths: Vec<Vec<Above>> = parts
        .iter()
        .map(|part| part.above.iter().rev().copied().collect())
        .collect();
    let branches: Vec<Branch<'_>> = paths.iter().map(Vec::as_slice).enumerate().collect();
    grown(&branches)
}

fn truths(sampled: &Sampled) -> Option<Vec<bool>> {
    sampled.parts.iter().map(|reading| reading.truth).collect()
}

fn fraction(before: f64, now: f64) -> Option<f64> {
    let reached = now == 0.0 && before.is_finite() && before != 0.0;
    Between::crossing(0, before, now)
        .map(|at| at.fraction)
        .or_else(|| reached.then_some(1.0))
}

pub(super) fn became_true(
    grid: FrameGrid,
    parts: &[Compared],
    before: &Sampled,
    now: &Sampled,
) -> Option<Between> {
    let consecutive = before.second + grid.point_seconds_at(now.second) == now.second;
    let opens = grid.opens(now.second);
    let rose = before.whole == Some(false) && now.whole == Some(true);
    if !consecutive || opens || !rose || parts.len() != now.parts.len() {
        return None;
    }
    let tree = tree(parts)?;
    let (was, is) = (truths(before)?, truths(now)?);
    if was.len() != is.len() || tree.holds(&was) || !tree.holds(&is) {
        return None;
    }
    let mut flips = Vec::new();
    for (index, (old, new)) in before.parts.iter().zip(&now.parts).enumerate() {
        if was[index] != is[index] {
            flips.push((fraction(old.gap?, new.gap?)?, index));
        }
    }
    flips.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut truths = was;
    for (position, (at, index)) in flips.iter().enumerate() {
        truths[*index] = is[*index];
        let tied = flips.get(position + 1).is_some_and(|next| next.0 == *at);
        if !tied && tree.holds(&truths) {
            return Some(Between {
                from: before.second,
                fraction: *at,
            });
        }
    }
    None
}

fn series(operand: &Operand) -> bool {
    matches!(operand.clock, OperandClock::Second | OperandClock::Bars(_))
}

fn gapped(part: &Compared) -> bool {
    let crosses = !matches!(part.relation, Relation::Equal | Relation::NotEqual);
    let numeric = part.left.is_numeric() && part.right.is_numeric();
    crosses && numeric && (series(&part.left) || series(&part.right))
}

fn truth_of(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(holds) => Some(*holds),
        _ => None,
    }
}

impl Condition {
    fn sampled(&self, second: u64) -> Sampled {
        let value = |slot: usize| self.evaluator.value(slot);
        let gap = |part: &Compared| {
            let left = value(part.left.slot).number()?;
            Some(left - value(part.right.slot).number()?)
        };
        let parts = self
            .compared
            .iter()
            .map(|part| Reading {
                truth: truth_of(value(part.slot)),
                gap: gapped(part).then(|| gap(part)).flatten(),
            })
            .collect();
        Sampled {
            second,
            whole: truth_of(value(self.evaluator.root())),
            parts,
        }
    }

    pub(super) fn crossing(&mut self, grid: FrameGrid, second: u64) -> Option<Between> {
        let now = self.sampled(second);
        let before = self.last.replace(now)?;
        became_true(grid, &self.compared, &before, self.last.as_ref()?)
    }
}

pub(super) fn crossings(
    grid: FrameGrid,
    conditions: &mut [Condition],
    second: u64,
) -> BTreeMap<usize, Between> {
    conditions
        .iter_mut()
        .enumerate()
        .filter_map(|(index, condition)| Some((index, condition.crossing(grid, second)?)))
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/crossing_walk.rs"]
mod tests;

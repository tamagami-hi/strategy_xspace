use crate::expr::compared::{Above, Compared, Operand, Rung};
use crate::expr::op::Slot;
use std::collections::HashMap;

pub(super) struct Shared {
    pub(super) slots: Vec<Slot>,
    pub(super) root: usize,
    pub(super) compared: Vec<Compared>,
}

pub(super) fn shared(slots: Vec<Slot>, root: usize, compared: Vec<Compared>) -> Shared {
    let mut kept: Vec<Slot> = Vec::with_capacity(slots.len());
    let mut first: HashMap<String, usize> = HashMap::new();
    let mut moved: Vec<usize> = Vec::with_capacity(slots.len());
    for Slot { op, clock } in slots {
        let op = op.moved(&moved);
        let key = format!("{clock:?} {op:?}");
        let at = *first.entry(key).or_insert_with(|| {
            kept.push(Slot { op, clock });
            kept.len() - 1
        });
        moved.push(at);
    }
    Shared {
        slots: kept,
        root: moved[root],
        compared: compared
            .into_iter()
            .map(|part| part_moved(part, &moved))
            .collect(),
    }
}

fn rung_moved(rung: Rung, to: &[usize]) -> Rung {
    Rung {
        slot: to[rung.slot],
        ..rung
    }
}

fn operand_moved(operand: Operand, to: &[usize]) -> Operand {
    let rungs = operand.rungs.into_iter();
    Operand {
        slot: to[operand.slot],
        rungs: rungs.map(|rung| rung_moved(rung, to)).collect(),
        ..operand
    }
}

fn above_moved(step: Above, to: &[usize]) -> Above {
    match step {
        Above::And(slot) => Above::And(to[slot]),
        Above::Or(slot) => Above::Or(to[slot]),
        Above::Not => Above::Not,
    }
}

fn part_moved(part: Compared, to: &[usize]) -> Compared {
    let above = part.above.into_iter();
    Compared {
        slot: to[part.slot],
        left: operand_moved(part.left, to),
        right: operand_moved(part.right, to),
        above: above.map(|step| above_moved(step, to)).collect(),
        ..part
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/check/shared.rs"]
mod tests;

use crate::whatif::behind::Behind;
use crate::whatif::errors::Dialled;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::paths::ready::{Along, Ready};
use crate::whatif::paths::{Paths, Swap, along};
use std::cell::RefCell;

#[derive(Debug, Clone, PartialEq)]
pub struct EachDay {
    pub lines: Paths,
    pub weights: Vec<f64>,
    pub ends_early: Vec<bool>,
}

pub fn each_day(
    around: (&Known, &Behind, &dyn Dialled),
    drawn: &Paths,
) -> Result<EachDay, NotKnown> {
    let from = drawn.from;
    let first = around.1.runs(from).into_iter().next();
    let first = first.ok_or(NotKnown::NoPastRun(from))?;
    let count = around.1.lenders(first).len();
    let ends_early = RefCell::new(vec![false; count]);
    let weights = RefCell::new(Vec::new());
    let day = |ready: &Ready, along: &Along<'_>| {
        let path = along.path as usize;
        let same = match along.last {
            Some([walk, _]) => {
                let same = ready.index.same_as(walk);
                ends_early.borrow_mut()[path] = same.is_none();
                same?
            }
            None => {
                let mut weights = weights.borrow_mut();
                if weights.is_empty() {
                    weights.extend_from_slice(ready.index.weights());
                }
                path
            }
        };
        let a_smile = ready.whose_smile().lent.iter().position(Option::is_some);
        Some([same, a_smile?])
    };
    let swap = Swap {
        any_morning: drawn.few_began_alike,
        ..Swap::default()
    };
    let lines = along(around, (count, 1), swap, day)?;
    Ok(EachDay {
        lines,
        weights: weights.into_inner(),
        ends_early: ends_early.into_inner(),
    })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/whatif/paths_each_day.rs"]
mod tests;

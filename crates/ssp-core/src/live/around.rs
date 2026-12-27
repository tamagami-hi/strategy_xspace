use crate::live::lists::Tokens;
use std::collections::{BTreeMap, BTreeSet};

pub const A_SIDE: usize = 50;
pub const MOVED_BY: usize = 10;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub joined: Vec<i64>,
    pub left: Vec<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{asked} options round the money are more than the {room} there is room for")]
pub struct TooMany {
    pub asked: usize,
    pub room: usize,
}

#[derive(Debug, Default)]
pub struct Around {
    middle: Option<usize>,
    held: BTreeSet<i64>,
}

fn nearest(strikes: &[i64], money: i64) -> usize {
    let above = strikes.partition_point(|strike| *strike < money);
    let below = above.saturating_sub(1);
    let away = |at: usize| strikes.get(at).map(|strike| strike.abs_diff(money));
    match (away(below), away(above)) {
        (Some(under), Some(over)) if over < under => above,
        _ => below,
    }
}

pub fn instruments(listed: &BTreeMap<i64, Tokens>, held: &BTreeSet<i64>) -> usize {
    let tokens = held.iter().filter_map(|strike| listed.get(strike));
    tokens.flatten().flatten().count()
}

impl Around {
    pub fn held(&self) -> &BTreeSet<i64> {
        &self.held
    }

    pub fn follow(
        &mut self,
        listed: &BTreeMap<i64, Tokens>,
        money: i64,
        room: usize,
    ) -> Result<Change, TooMany> {
        let strikes: Vec<i64> = listed.keys().copied().collect();
        let middle = nearest(&strikes, money);
        let stays = |held: usize| middle.abs_diff(held) < MOVED_BY;
        if strikes.is_empty() || self.middle.is_some_and(stays) {
            return Ok(Change::default());
        }
        let last = strikes.len().min(middle + A_SIDE + 1);
        let window = strikes[middle.saturating_sub(A_SIDE)..last].iter().copied();
        let window: BTreeSet<i64> = window.collect();
        let asked = instruments(listed, &window);
        if asked > room {
            return Err(TooMany { asked, room });
        }
        let mut held: BTreeSet<i64> = self.held.union(&window).copied().collect();
        while instruments(listed, &held) > room {
            let ends = [held.first(), held.last()].into_iter().flatten().copied();
            let Some(farthest) = ends.max_by_key(|strike| strike.abs_diff(money)) else {
                break;
            };
            held.remove(&farthest);
        }
        let change = Change {
            joined: held.difference(&self.held).copied().collect(),
            left: self.held.difference(&held).copied().collect(),
        };
        (self.middle, self.held) = (Some(middle), held);
        Ok(change)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/around.rs"]
mod tests;

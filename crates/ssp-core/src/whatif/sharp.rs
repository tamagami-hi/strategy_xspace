use crate::whatif::form::Way;

pub const SHARP: f64 = 50.0;
const BEGINS_WITHIN: f64 = 10.0;
const MOST_TAKEN_BACK: f64 = SHARP;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sharp {
    pub way: Way,
    pub began: usize,
    pub furthest: usize,
}

impl Sharp {
    pub fn took(self) -> usize {
        self.furthest - self.began
    }
}

#[derive(Debug, Clone, Copy)]
struct Going {
    found: Sharp,
    turned_at: f64,
}

impl Going {
    fn takes(&mut self, levels: &[f64], at: usize) -> bool {
        let furthest = levels[self.found.furthest];
        let further = away(self.found.way, (furthest, levels[at]));
        if further > 0.0 {
            self.found.furthest = at;
        }
        let half = (furthest - self.turned_at).abs() / 2.0;
        -further < half.min(MOST_TAKEN_BACK)
    }
}

fn away(way: Way, (from, to): (f64, f64)) -> f64 {
    match way {
        Way::Fall => from - to,
        Way::Rise => to - from,
    }
}

fn begun(levels: &[f64], turns: [usize; 2], at: usize) -> Option<Going> {
    let of = |way: Way, turn: usize| {
        let turned_at = levels[turn];
        let is_near = |place: &usize| (levels[*place] - turned_at).abs() <= BEGINS_WITHIN;
        let sharp = away(way, (turned_at, levels[at])) >= SHARP;
        sharp.then(|| Going {
            found: Sharp {
                way,
                began: (turn..at).rev().find(is_near).unwrap_or(turn),
                furthest: at,
            },
            turned_at,
        })
    };
    let [lowest, highest] = turns;
    of(Way::Rise, lowest).or_else(|| of(Way::Fall, highest))
}

pub fn last_sharp(levels: &[f64]) -> Option<Sharp> {
    let (mut turns, mut going, mut last) = ([0, 0], None::<Going>, None);
    for (at, level) in levels.iter().enumerate() {
        if let Some(mut held) = going {
            going = held.takes(levels, at).then_some(held);
            last = Some(held.found);
            if going.is_some() {
                continue;
            }
            turns = [held.found.furthest; 2];
        }
        if *level < levels[turns[0]] {
            turns[0] = at;
        }
        if *level > levels[turns[1]] {
            turns[1] = at;
        }
        going = begun(levels, turns, at);
        last = going.map_or(last, |begun| Some(begun.found));
    }
    last
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/sharp.rs"]
mod tests;

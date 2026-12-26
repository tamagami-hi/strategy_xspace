use crate::whatif::behind::Behind;
use crate::whatif::form::Way;
use crate::whatif::known::Known;
use crate::whatif::paths::Paths;
use crate::whatif::spot::MINUTE;

pub const LEGS: [f64; 4] = [0.5, 0.75, 1.0, 1.25];
pub const BACKS: [f64; 3] = [0.5, 0.75, 1.0];
pub const HARD: usize = 1;
pub const HARD_LEG: f64 = LEGS[HARD];
const FULL: usize = 1;
const DECIDED_AT: usize = 30;
const UNTIL: usize = 360;
const TRADING_DAYS: f64 = 250.0;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leg {
    pub from: usize,
    pub turn: usize,
    pub size: f64,
    pub back: f64,
}

pub fn largest_leg(logs: &[f64], way: Way) -> Option<Leg> {
    let sign = match way {
        Way::Fall => 1.0,
        Way::Rise => -1.0,
    };
    let level = |at: usize| sign * logs[at];
    let mut leg = Leg {
        from: 0,
        turn: 0,
        size: 0.0,
        back: 0.0,
    };
    let mut highest = 0;
    logs.first()?;
    for at in 0..logs.len() {
        if level(at) > level(highest) {
            highest = at;
        }
        let fallen = level(highest) - level(at);
        if fallen > leg.size {
            (leg.from, leg.turn, leg.size) = (highest, at, fallen);
        }
    }
    let after = (leg.turn..logs.len()).map(level);
    let back = after.fold(f64::NEG_INFINITY, f64::max) - level(leg.turn);
    (leg.size > 0.0).then(|| Leg {
        back: back / leg.size,
        ..leg
    })
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Counted {
    pub of: usize,
    pub table: [[usize; BACKS.len()]; LEGS.len()],
    pub turned_at: Vec<usize>,
}

impl Counted {
    fn add(&mut self, leg: Option<Leg>, usual: f64) -> bool {
        self.of += 1;
        let Some(leg) = leg else {
            return false;
        };
        for (row, least) in self.table.iter_mut().zip(LEGS) {
            for (count, back) in row.iter_mut().zip(BACKS) {
                *count += usize::from(leg.size >= least * usual && leg.back >= back);
            }
        }
        let turned = leg.size >= LEGS[HARD] * usual && leg.back >= BACKS[FULL];
        if turned {
            self.turned_at.push(leg.turn);
        }
        turned
    }

    pub fn turned(&self) -> usize {
        self.table[HARD][FULL]
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Turns {
    pub ways: [Counted; Way::ALL.len()],
    pub either: usize,
}

impl Turns {
    pub fn add(&mut self, logs: &[f64], usual: f64) {
        let mut turned = false;
        for (counted, way) in self.ways.iter_mut().zip(Way::ALL) {
            turned |= counted.add(largest_leg(logs, way), usual);
        }
        self.either += usize::from(turned);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DaysThatTurn {
    pub until: usize,
    pub usual: f64,
    pub paths: Turns,
    pub past_days: Turns,
    pub sizes: [f64; 2],
}

#[derive(Debug, Clone, Copy, Default)]
struct Size {
    sum: f64,
    count: f64,
}

impl Size {
    fn add(&mut self, size: f64) {
        (self.sum, self.count) = (self.sum + size, self.count + 1.0);
    }
}

fn usual_move(vix: f64) -> f64 {
    vix / TRADING_DAYS.sqrt()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotCounted {
    TooLate,
    NoVolatility,
}

impl NotCounted {
    pub fn name(self) -> &'static str {
        match self {
            Self::TooLate => "too_late",
            Self::NoVolatility => "no_volatility",
        }
    }
}

pub fn turns_until(
    known: &Known,
    behind: &Behind,
    from: usize,
) -> Result<(usize, f64), NotCounted> {
    let until = UNTIL.min(behind.close());
    if from >= until {
        return Err(NotCounted::TooLate);
    }
    let decided = known.hours().open + DECIDED_AT as u64 * MINUTE;
    let vix = match from < DECIDED_AT {
        true => known.india_vix(),
        false => known.vix().at(decided),
    };
    let vix = vix.ok_or(NotCounted::NoVolatility)?;
    Ok((until, usual_move(vix / PERCENT)))
}

pub fn days_that_turn(
    known: &Known,
    behind: &Behind,
    paths: &Paths,
) -> Result<DaysThatTurn, NotCounted> {
    let from = paths.from;
    let (until, usual) = turns_until(known, behind, from)?;
    let size = |logs: &[f64]| {
        let known = logs.windows(2).take_while(|two| !two[1].is_nan());
        let moves = known.map(|two| (two[1] - two[0]).powi(2));
        moves.sum::<f64>().sqrt()
    };
    let mut sizes = [Size::default(); 2];
    let mut drawn = Turns::default();
    for path in 0..paths.count {
        let level = |at: usize| f64::from(paths.spot(at)[path]).ln();
        let logs: Vec<f64> = (0..=until - from).map(level).collect();
        sizes[0].add(size(&logs) / usual);
        drawn.add(&logs, usual);
    }
    let mut then = Turns::default();
    for day in behind.alike() {
        let walk = behind.walk(day);
        let vix = walk.vix(from.min(DECIDED_AT));
        if let Some(vix) = vix.filter(|_| walk.holds(from, until)) {
            let (logs, usual) = (&walk.logs()[from..=until], usual_move(vix));
            sizes[1].add(size(logs) / usual);
            then.add(logs, usual);
        }
    }
    Ok(DaysThatTurn {
        until,
        usual,
        paths: drawn,
        past_days: then,
        sizes: sizes.map(|size| size.sum / size.count),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/turns.rs"]
mod tests;

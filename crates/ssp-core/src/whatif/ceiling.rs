use crate::archive::chain::columns::Side;
use crate::whatif::by_week::ByWeek;
use crate::whatif::errors::{Dialled, Distance, Hour, SIMPLE, errors_seen, time_value};
use crate::whatif::form::{After, Way};
use crate::whatif::judge::{Contract, Judged, Pair};
use crate::whatif::redraw::middle_90;
use std::collections::BTreeMap;
use time::Date;

pub const RULES: usize = 5;
pub const SHARED: usize = 0;
pub const A_GAIN: f64 = 0.01;
pub const LENGTHS: [After; 3] = [After::Sixty, After::Long, After::Close];
const A_SIDE: usize = 30;
const SHIFTS: usize = 2 * A_SIDE + 1;
const A_STEP: f64 = 0.005;
const LEAST_DAYS: usize = 40;

type Curve = [f32; SHIFTS];
pub type EachLength = [f64; LENGTHS.len()];

fn shift(at: usize) -> f64 {
    (at as f64 - A_SIDE as f64) * A_STEP
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub after: After,
    pub way: Way,
    pub is_a_put: bool,
    pub distance: Distance,
    pub hour: Option<Hour>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CeilingDay {
    pub date: Date,
    pub days_left: usize,
    cells: BTreeMap<Cell, Box<[Curve; RULES]>>,
}

pub fn ceiling_day(day: &Judged, start_every: u64, dialled: &[&dyn Dialled; RULES]) -> CeilingDay {
    let mut options = [0_u32; LENGTHS.len()];
    let mut sums: BTreeMap<Cell, Box<[[f64; SHIFTS]; RULES]>> = BTreeMap::new();
    let seen = |pair: &Pair<'_>, contract: &Contract, prices: &[f64]| {
        let Some(length) = LENGTHS.iter().position(|after| *after == pair.key.after) else {
            return;
        };
        options[length] += 1;
        let cell = Cell {
            after: pair.key.after,
            way: pair.key.way,
            is_a_put: contract.side == Side::Put,
            distance: Distance::of(contract.distance),
            hour: Some(Hour::of(pair.start - day.hours.open)),
        };
        let worth = contract.real - time_value(contract, pair.ahead.strike_at(0.0));
        let nothing = || Box::new([[0.0; SHIFTS]; RULES]);
        let sums = sums.entry(cell).or_insert_with(nothing);
        for (sums, price) in sums.iter_mut().zip(&prices[SIMPLE..]) {
            for (at, sum) in sums.iter_mut().enumerate() {
                *sum += (price + shift(at) * (price - worth) - contract.real).abs();
            }
        }
    };
    let errors = errors_seen(day, day.starts(start_every), dialled, seen);
    let mean = |(cell, sums): (Cell, Box<[[f64; SHIFTS]; RULES]>)| {
        let length = LENGTHS.iter().position(|after| *after == cell.after);
        let count = f64::from(length.map_or(0, |length| options[length]));
        let curves = sums.map(|sums| sums.map(|sum| (sum / count) as f32));
        (cell, Box::new(curves))
    };
    CeilingDay {
        date: errors.date,
        days_left: errors.days_left,
        cells: sums.into_iter().map(mean).collect(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taught {
    ByTheOtherYears,
    ByTheirOwn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shifted {
    Not,
    ByCell,
    ByCellAndHour,
}

impl Shifted {
    fn cell(self, cell: Cell) -> Cell {
        let hour = cell.hour.filter(|_| self == Self::ByCellAndHour);
        Cell { hour, ..cell }
    }
}

struct Behind {
    years: BTreeMap<i32, (usize, [f64; SHIFTS])>,
}

impl Behind {
    fn best(&self, taught: impl Fn(i32) -> bool) -> usize {
        let (mut days, mut sums) = (0, [0.0; SHIFTS]);
        for (_, (held, each)) in self.years.iter().filter(|(year, _)| taught(**year)) {
            days += held;
            sums.iter_mut()
                .zip(each)
                .for_each(|(sum, value)| *sum += value);
        }
        let from_nothing = (0..=A_SIDE).flat_map(|away| [A_SIDE + away, A_SIDE - away]);
        let least = from_nothing.reduce(|best, at| if sums[at] < sums[best] { at } else { best });
        least.filter(|_| days >= LEAST_DAYS).unwrap_or(A_SIDE)
    }

    fn days(&self) -> usize {
        self.years.values().map(|(days, _)| days).sum()
    }
}

fn behind(days: &[&CeilingDay], rule: usize, shifted: Shifted) -> BTreeMap<Cell, Behind> {
    let mut found: BTreeMap<Cell, Behind> = BTreeMap::new();
    for day in days {
        let mut last = None;
        for (cell, curves) in &day.cells {
            let cell = shifted.cell(*cell);
            let of = found.entry(cell).or_insert_with(|| Behind {
                years: BTreeMap::new(),
            });
            let nothing = || (0, [0.0; SHIFTS]);
            let (held, sums) = of.years.entry(day.date.year()).or_insert_with(nothing);
            *held += usize::from(last != Some(cell));
            last = Some(cell);
            for (sum, value) in sums.iter_mut().zip(&curves[rule]) {
                *sum += f64::from(*value);
            }
        }
    }
    found
}

pub fn misses(
    days: &[&CeilingDay],
    rule: usize,
    (shifted, taught): (Shifted, Taught),
) -> Vec<EachLength> {
    let behind = match shifted {
        Shifted::Not => BTreeMap::new(),
        _ => behind(days, rule, shifted),
    };
    let mut best: BTreeMap<(Cell, i32), usize> = BTreeMap::new();
    let mut at = |cell: Cell, year: i32| {
        let Some(held) = behind.get(&cell) else {
            return A_SIDE;
        };
        *best
            .entry((cell, year))
            .or_insert_with(|| held.best(|other| taught == Taught::ByTheirOwn || other != year))
    };
    let mut of = |day: &&CeilingDay| {
        let mut sums = EachLength::default();
        for (cell, curves) in &day.cells {
            let place = LENGTHS.iter().position(|after| *after == cell.after);
            let shift = at(shifted.cell(*cell), day.date.year());
            place
                .into_iter()
                .for_each(|place| sums[place] += f64::from(curves[rule][shift]));
        }
        sums
    };
    days.iter().map(&mut of).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Leaning {
    pub cell: Cell,
    pub days: usize,
    pub shift: f64,
    pub is_inside: bool,
}

pub fn leanings(days: &[&CeilingDay], rule: usize) -> Vec<Leaning> {
    let each = behind(days, rule, Shifted::ByCell).into_iter();
    let of = |(cell, held): (Cell, Behind)| {
        let best = held.best(|_| true);
        Leaning {
            cell,
            days: held.days(),
            shift: shift(best),
            is_inside: (1..SHIFTS - 1).contains(&best),
        }
    };
    each.map(of).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Less {
    pub each: EachLength,
    pub together: f64,
    pub range: Option<[f64; 2]>,
    pub in_redraws: f64,
}

pub fn less(dates: &[Date], old: &[EachLength], new: &[EachLength]) -> Less {
    let sum = |days: &[EachLength], length: usize| days.iter().map(|day| day[length]).sum::<f64>();
    let every =
        |days: &[EachLength]| -> Vec<f64> { days.iter().map(|day| day.iter().sum()).collect() };
    let (before, after) = (every(old), every(new));
    let weeks = ByWeek::of(dates.iter().copied());
    let again = weeks.redrawn([&before, &after]);
    let of = |old: f64, new: f64| 1.0 - new / old;
    let again: Vec<f64> = again.iter().map(|[old, new]| of(*old, *new)).collect();
    let reached = again.iter().filter(|less| **less >= A_GAIN).count();
    Less {
        each: std::array::from_fn(|length| of(sum(old, length), sum(new, length))),
        together: of(before.iter().sum(), after.iter().sum()),
        in_redraws: reached as f64 / again.len() as f64,
        range: middle_90(again),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ceiling.rs"]
pub(crate) mod tests;

use crate::sweep::seeded::SplitMix64;
use crate::whatif::by_week::{ByWeek, REDRAWS};
use crate::whatif::cloud::Columns;
use crate::whatif::judging::Start;
use crate::whatif::seen::usual_move;
use crate::whatif::stays::average_gaps;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::Date;

pub const STACKS: [usize; 8] = [1, 5, 10, 25, 50, 100, 250, usize::MAX];
pub const RANKED_AFTER: [usize; 4] = [15, 30, 60, 120];
pub const LATER: [Option<usize>; 4] = [Some(15), Some(30), Some(60), None];
const CELLS: usize = STACKS.len() * RANKED_AFTER.len() * LATER.len();
const MAIN: (usize, usize, usize) = (3, 2, 2);
const LOTS: usize = 200;
const LOT: u64 = 0x5E34_0850;
const COINS: u64 = 0x5E34_0851;
const NEEDED: f64 = 0.98;
const LIT: f64 = 2.05;
const CHOSEN_UNTIL: i32 = 2022;
const A_FIFTH: usize = 5;
const PERCENT: f64 = 100.0;

type Asked = (usize, usize, usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FarSide {
    pub of_the_stack: usize,
    pub stack: usize,
    pub came: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StacksSeen {
    pub date: Date,
    pub cells: Vec<Option<f64>>,
    pub by_lot: f64,
    pub far: [FarSide; 2],
}

fn cell((stack, ranked, later): Asked) -> usize {
    (stack * RANKED_AFTER.len() + ranked) * LATER.len() + later
}

pub fn one_a_past_day(gaps: &[f64], first_days: &[u32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..gaps.len())
        .filter(|path| !gaps[*path].is_nan())
        .collect();
    order.sort_by(|a, b| gaps[*a].total_cmp(&gaps[*b]).then(a.cmp(b)));
    let mut listed = BTreeSet::new();
    order.retain(|path| listed.insert(first_days[*path]));
    order
}

fn moved(columns: &Columns<'_>, path: usize, (from, to): (usize, usize)) -> f64 {
    f64::from(columns.at(to)[path] / columns.at(from)[path]).ln()
}

pub fn side(moves: impl Iterator<Item = f64>) -> f64 {
    let (mut up, mut down) = (0_usize, 0_usize);
    for moved in moves {
        up += usize::from(moved > 0.0);
        down += usize::from(moved < 0.0);
    }
    match up.cmp(&down) {
        std::cmp::Ordering::Greater => 1.0,
        std::cmp::Ordering::Less => -1.0,
        std::cmp::Ordering::Equal => 0.0,
    }
}

pub fn stacks_seen<D>(start: &Start<'_, D>) -> Option<StacksSeen> {
    let vix = start.known.india_vix()? / PERCENT;
    let (paths, real) = (start.paths.spots(), start.way.column());
    let last = start.way.ended.unwrap_or(real.minutes() - 1);
    let first_days = &start.paths.runs.first()?.taken;
    let mut cells = vec![None; CELLS];
    let mut main = None;
    for (ranked, after) in RANKED_AFTER.into_iter().enumerate() {
        if after >= last {
            continue;
        }
        let gaps = average_gaps(&paths, &real, (1, after));
        let order = one_a_past_day(&gaps, first_days);
        for (later, minutes) in LATER.into_iter().enumerate() {
            let to = minutes.map_or(last, |minutes| after + minutes);
            if to > last {
                continue;
            }
            let usual = usual_move(vix, to - after);
            let came = moved(&real, 0, (after, to)) / usual;
            let each: Vec<f64> = order
                .iter()
                .map(|path| moved(&paths, *path, (after, to)) / usual)
                .collect();
            for (stack, count) in STACKS.into_iter().enumerate() {
                let of = side(each.iter().copied().take(count));
                cells[cell((stack, ranked, later))] = Some(of * came);
            }
            if (ranked, later) == (MAIN.1, MAIN.2) {
                main = Some((each, came));
            }
        }
    }
    let (each, came) = main?;
    let stack = STACKS[MAIN.0].min(each.len());
    let far = [1.0, -1.0].map(|sign| FarSide {
        of_the_stack: each[..stack]
            .iter()
            .filter(|moved| sign * **moved > 1.0)
            .count(),
        stack,
        came: sign * came > 1.0,
    });
    Some(StacksSeen {
        date: start.known.date(),
        cells,
        by_lot: by_lot(&each, stack, start.known.date()) * came,
        far,
    })
}

fn by_lot(each: &[f64], stack: usize, date: Date) -> f64 {
    let day = u64::from(date.to_julian_day().unsigned_abs());
    let mut dice = SplitMix64::new(LOT ^ (day << 20));
    let mut held = each.to_vec();
    let mut sides = 0.0;
    for _ in 0..LOTS {
        for place in 0..stack {
            let left = (held.len() - place) as u64;
            held.swap(place, place + dice.below(left) as usize);
        }
        sides += side(held[..stack].iter().copied());
    }
    sides / LOTS as f64
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

fn spreads(weeks: &[f64], signs: impl Fn(usize) -> f64) -> f64 {
    let sum: f64 = weeks
        .iter()
        .enumerate()
        .map(|(at, week)| signs(at) * week)
        .sum();
    let squares: f64 = weeks.iter().map(|week| week * week).sum();
    sum / squares.sqrt()
}

fn cells_json(seen: &[StacksSeen]) -> Value {
    let weeks = ByWeek::of(seen.iter().map(|day| day.date));
    let column = |at: usize| -> Vec<Option<f64>> { seen.iter().map(|day| day.cells[at]).collect() };
    let sums: Vec<Vec<f64>> = (0..CELLS)
        .map(|at| {
            let scores = column(at).into_iter().map(Option::unwrap_or_default);
            weeks.sums(&scores.collect::<Vec<f64>>())
        })
        .collect();
    let lit = |signs: &dyn Fn(usize) -> f64| {
        let far = sums.iter().map(|weeks| spreads(weeks, signs));
        far.filter(|far| *far > LIT).count()
    };
    let mut dice = SplitMix64::new(COINS);
    let mut by_luck: Vec<usize> = (0..REDRAWS)
        .map(|_| {
            let coins: Vec<f64> = (0..weeks.weeks)
                .map(|_| [1.0, -1.0][dice.below(2) as usize])
                .collect();
            lit(&|week| coins[week])
        })
        .collect();
    by_luck.sort_unstable();
    let mut cells = Vec::with_capacity(CELLS);
    for (stack, count) in STACKS.into_iter().enumerate() {
        for (ranked, after) in RANKED_AFTER.into_iter().enumerate() {
            for (later, minutes) in LATER.into_iter().enumerate() {
                let at = cell((stack, ranked, later));
                let scores: Vec<f64> = column(at).into_iter().flatten().collect();
                cells.push(json!({
                    "stack": (count != usize::MAX).then_some(count),
                    "ranked_after_minutes": after,
                    "over_the_next_minutes": minutes,
                    "days": scores.len(),
                    "score": mean(&scores),
                    "spreads_above_nothing": mean(&scores).map(|_| spreads(&sums[at], |_| 1.0)),
                }));
            }
        }
    }
    json!({
        "cells": cells,
        "above_nothing_by_2_05_spreads": lit(&|_| 1.0),
        "by_luck_alone": {
            "middle": by_luck.get(by_luck.len() / 2),
            "two_in_a_hundred_more_than": by_luck.get(by_luck.len() * 98 / 100),
        },
    })
}

fn far_json(seen: &[StacksSeen]) -> Value {
    let sides = || seen.iter().flat_map(|day| day.far);
    let counted = |holds: &dyn Fn(FarSide) -> bool| {
        let (mut days, mut came) = (0_usize, 0_usize);
        for side in sides().filter(|side| holds(*side)) {
            days += 1;
            came += usize::from(side.came);
        }
        json!({"sides": days, "index_went_there": came})
    };
    json!({
        "a_fifth_or_more_go_there": counted(&|side| A_FIFTH * side.of_the_stack >= side.stack),
        "fewer_do": counted(&|side| side.of_the_stack > 0 && A_FIFTH * side.of_the_stack < side.stack),
        "none_does": counted(&|side| side.of_the_stack == 0),
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Majority {
    pub score: f64,
    pub above_nothing: f64,
    pub above_the_lot: f64,
    pub until_2022: Option<f64>,
    pub later: Option<f64>,
}

impl Majority {
    pub fn of(seen: &[StacksSeen]) -> Option<Self> {
        let at = cell(MAIN);
        let days = seen.iter().filter_map(|day| Some((day, day.cells[at]?)));
        let days: Vec<(&StacksSeen, f64)> = days.collect();
        let weeks = ByWeek::of(days.iter().map(|(day, _)| day.date));
        let scores: Vec<f64> = days.iter().map(|(_, score)| *score).collect();
        let over: Vec<f64> = days.iter().map(|(day, score)| score - day.by_lot).collect();
        let years = |holds: fn(i32) -> bool| {
            let of = days.iter().filter(|(day, _)| holds(day.date.year()));
            mean(&of.map(|(_, score)| *score).collect::<Vec<f64>>())
        };
        Some(Self {
            score: mean(&scores)?,
            above_nothing: weeks.share_above_nothing(&scores)?,
            above_the_lot: weeks.share_above_nothing(&over)?,
            until_2022: years(|year| year <= CHOSEN_UNTIL),
            later: years(|year| year > CHOSEN_UNTIL),
        })
    }

    pub fn passes(self) -> bool {
        let years = [self.until_2022, self.later];
        let years = years.iter().all(|mean| mean.is_some_and(|mean| mean > 0.0));
        self.above_nothing >= NEEDED && self.above_the_lot >= NEEDED && years
    }
}

pub fn stacks_json(seen: &[StacksSeen]) -> Value {
    let majority = Majority::of(seen);
    json!({
        "passes": majority.is_some_and(Majority::passes),
        "days": seen.len(),
        "the_majority_of_25": majority.map(|found| json!({
            "score_in_usual_moves": found.score,
            "above_nothing_in": found.above_nothing,
            "above_a_stack_by_lot_in": found.above_the_lot,
            "up_to_2022": found.until_2022,
            "after_2022": found.later,
        })),
        "every_stack": cells_json(seen),
        "the_minority": far_json(seen),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/stacks.rs"]
mod tests;

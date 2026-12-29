use crate::whatif::bends_read::Bends;
use crate::whatif::growth::{Growth, PLACES};
use crate::whatif::later::{Bending, Later};
use crate::whatif::usual::{NearDay, Usual, usual_of};
use serde_json::{Value, json};
use std::ops::RangeInclusive;

const EVERY_GROUP: usize = Later::ALL.len();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    OneForAll,
    EachItsOwn,
}

impl Line {
    pub const ALL: [Self; 2] = [Self::OneForAll, Self::EachItsOwn];

    pub fn name(self) -> &'static str {
        match self {
            Self::OneForAll => "one_line",
            Self::EachItsOwn => "each_its_own",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub growth: Growth,
    pub ranges: [Option<[f64; 2]>; PLACES.len()],
    pub days: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearsLines {
    pub year: i32,
    pub each: [[Option<Told>; EVERY_GROUP]; Line::ALL.len()],
}

fn told<const KINDS: usize>(usual: &Usual<KINDS>, kind: usize, days: usize) -> Told {
    Told {
        growth: usual.growth[kind],
        ranges: usual.ranges,
        days,
    }
}

pub fn lines(
    days: &[Bending],
    years: RangeInclusive<i32>,
    (least_days, redraws): (usize, usize),
) -> Vec<YearsLines> {
    let of = |year: i32| {
        let before = days.iter().filter(|day| day.date.year() < year);
        let before: Vec<(Later, &Bending)> = before
            .filter_map(|day| Some((Later::of(day.days_left)?, day)))
            .collect();
        let is_held = |group: Later| {
            let its = before.iter().filter(|(held, _)| *held == group);
            its.count() >= least_days
        };
        let every: Vec<NearDay<'_>> = before
            .iter()
            .map(|(group, day)| NearDay {
                kind: *group as usize,
                smiles: &day.smiles,
                grown: &day.by_day,
            })
            .collect();
        let seed = (year as u64) << 8;
        let one = usual_of::<EVERY_GROUP>(&every, redraws, seed);
        let one = Later::ALL.map(|group| {
            let one = one.as_ref().filter(|_| is_held(group));
            Some(told(one?, group as usize, every.len()))
        });
        let own = Later::ALL.map(|group| {
            let its = every.iter().filter(|day| day.kind == group as usize);
            let its: Vec<NearDay<'_>> = its.map(|day| NearDay { kind: 0, ..*day }).collect();
            let seed = seed + 1 + group as u64;
            let usual = is_held(group).then(|| usual_of::<1>(&its, redraws, seed));
            Some(told(&usual??, 0, its.len()))
        });
        YearsLines {
            year,
            each: [one, own],
        }
    };
    years.map(of).collect()
}

pub fn bends_of_a_line(years: &[YearsLines], (line, group): (Line, Later)) -> Bends {
    let held = years.iter().filter_map(|held| {
        let told = held.each[line as usize][group as usize].as_ref()?;
        Some((held.year, told.growth))
    });
    Bends::further(held)
}

pub fn lines_json(years: &[YearsLines]) -> Value {
    let mut rows = Vec::new();
    for held in years {
        for line in Line::ALL {
            for group in Later::ALL {
                let Some(told) = &held.each[line as usize][group as usize] else {
                    continue;
                };
                rows.push(json!({
                    "year": held.year,
                    "line": line.name(),
                    "group": group.name(),
                    "days": told.days,
                    "gain": told.growth.gain,
                    "ranges": told.ranges,
                    "level": told.growth.level,
                }));
            }
        }
    }
    json!({"places": PLACES, "each": rows})
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/later_usual.rs"]
mod tests;

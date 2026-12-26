use crate::whatif::alone::Needed;
use crate::whatif::cells::{DayCells, day_cells};
use crate::whatif::fast::largest_within_an_hour;
use crate::whatif::form::{Dial, Form, Key, Kind, Way};
use crate::whatif::judge::{Judged, Missed, OUTSIDE};
use crate::whatif::make::{Making, Ranges, YearRule, median};
use crate::whatif::measure::{LeftOut, NO_OPTION};
use crate::whatif::memory::Memory;
use crate::whatif::nights::{Evening, Morning, evening, morning};
use crate::whatif::numbers::Numbers;
use crate::whatif::times::Times;
use crate::whatif::versions::SHOWN;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

const WIDENED_AT_MOST: usize = 3;
const FINER_AT_MOST: usize = 2;

pub(super) type Month = (i32, u8);

pub(super) fn month(date: Date) -> Month {
    (date.year(), u8::from(date.month()))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Looked {
    pub date: Date,
    pub days_left: usize,
    pub largest: [f64; Way::ALL.len()],
    pub forward_gap: Option<f64>,
    pub missed: Missed,
}

pub(super) struct Settled {
    pub numbers: Numbers,
    pub first: First,
    pub left_out: LeftOut,
}

pub(super) struct Remembered {
    pub numbers: Numbers,
    pub cells: Vec<DayCells>,
    pub made: [Vec<YearRule>; Memory::TRIED.len()],
}

pub(super) struct Search<L> {
    pub look: L,
    pub needed: Needed,
    pub times: Vec<Times>,
    pub threads: usize,
}

impl<L: Fn(&Numbers, &Needed) -> (Vec<FirstLook>, LeftOut)> Search<L> {
    fn looked(&self, numbers: &Numbers) -> (First, LeftOut) {
        let (looked, left_out) = (self.look)(numbers, &self.needed);
        (First::of(looked), left_out)
    }

    pub fn settled(&self, numbers: &Numbers) -> Settled {
        let mut numbers = numbers.clone();
        let (mut widened, mut refined) = (0, 0);
        loop {
            let (first, left_out) = self.looked(&numbers);
            let alike = |_, _| Memory::AllAlike;
            let made = self.made(&first.cells, &numbers, Ranges::None, alike);
            if widened < WIDENED_AT_MOST && !made.iter().all(YearRule::all_inside) {
                numbers = numbers.wider();
                widened += 1;
                continue;
            }
            match numbers.finer(&best_dials(&made)) {
                Some(finer) if refined < FINER_AT_MOST => numbers = finer,
                _ => {
                    return Settled {
                        numbers,
                        first,
                        left_out,
                    };
                }
            }
            refined += 1;
        }
    }

    pub fn remembered(&self, settled: &Numbers, cells: Vec<DayCells>) -> Remembered {
        let (numbers, cells) = match settled.filled() {
            Some(filled) => {
                drop(cells);
                let (first, _) = self.looked(&filled);
                (filled, first.cells)
            }
            None => (settled.clone(), cells),
        };
        let made =
            Memory::TRIED.map(|memory| self.made(&cells, &numbers, Ranges::None, |_, _| memory));
        Remembered {
            numbers,
            cells,
            made,
        }
    }

    pub fn made(
        &self,
        days: &[DayCells],
        numbers: &Numbers,
        ranges: Ranges,
        memory: impl Fn(i32, Form) -> Memory,
    ) -> Vec<YearRule> {
        let of = |times: &Times| {
            let making = Making {
                days,
                times,
                numbers,
                ranges,
                threads: self.threads,
            };
            making.year(|form| memory(times.year, form))
        };
        let made = self.times.iter().map(of);
        made.filter(|rule| !rule.is_empty()).collect()
    }

    pub fn by_the_month(
        &self,
        held: &Remembered,
        months: &BTreeSet<Month>,
    ) -> BTreeMap<Month, Vec<YearRule>> {
        let mut found = BTreeMap::new();
        for (year, month) in months {
            let Some(times) = self.times.iter().find(|times| times.year == *year) else {
                continue;
            };
            let making = Making {
                days: &held.cells,
                times,
                numbers: &held.numbers,
                ranges: Ranges::None,
                threads: self.threads,
            };
            let rules = Memory::TRIED.map(|memory| making.month(*month, (SHOWN, memory)));
            found.insert((*year, *month), rules.into());
        }
        found
    }
}

pub(super) type FirstLook = (Looked, DayCells, Option<Evening>, Option<Morning>);

#[derive(Default)]
pub(super) struct First {
    pub looked: Vec<Looked>,
    pub cells: Vec<DayCells>,
    pub evenings: Vec<Evening>,
    pub mornings: Vec<Morning>,
}

impl First {
    fn of(held: Vec<FirstLook>) -> Self {
        let mut first = Self::default();
        for (looked, cells, evening, morning) in held {
            first.looked.push(looked);
            first.cells.push(cells);
            first.evenings.extend(evening);
            first.mornings.extend(morning);
        }
        first
    }
}

pub(super) fn looked_at(
    judged: &Judged,
    numbers: &Numbers,
    needed: &Needed,
) -> Result<FirstLook, &'static str> {
    let (mut missed, mut options, mut outside) = (judged.unread.clone(), 0, 0);
    let cells = day_cells(judged, (numbers, needed), &mut missed, |pair| {
        let every = pair.contracts.iter();
        let every = every.filter(|contract| contract.reads.are_for_every_rule());
        let read = every.count() as u64;
        options += read;
        outside += pair.contracts.len() as u64 - read;
    });
    if options == 0 {
        return Err(NO_OPTION);
    }
    if outside > 0 {
        *missed.entry(OUTSIDE.to_string()).or_default() += outside;
    }
    let looked = Looked {
        date: judged.day.date,
        days_left: judged.day.days_left,
        largest: Way::ALL.map(|way| largest_within_an_hour(&judged.minutes, judged.hours, way)),
        forward_gap: forward_gap(judged, numbers.start_every),
        missed,
    };
    Ok((looked, cells, evening(judged), morning(judged)))
}

fn forward_gap(judged: &Judged, start_every: u64) -> Option<f64> {
    let cuts = judged.starts(start_every).map(|start| judged.cut(start));
    let gaps = cuts.filter_map(|cut| cut.ok()?.forward_gap.map(f64::abs));
    median(gaps.collect())
}

fn best_dials(years: &[YearRule]) -> Vec<f64> {
    let mut found = Vec::new();
    for rule in years {
        for form in Form::all().filter(|form| form.kind != Kind::GrowsWithTheMove) {
            for made in Key::all().filter_map(|key| rule.at(form, key)) {
                match made.dial {
                    Dial::One { dial } => found.push(dial),
                    Dial::CalmAndNervous { calm, nervous, .. } => found.extend([calm, nervous]),
                    Dial::GrowsWithTheMove { .. } => {}
                }
            }
        }
    }
    found
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/search.rs"]
mod tests;

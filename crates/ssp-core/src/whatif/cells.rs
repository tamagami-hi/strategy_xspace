use crate::whatif::alone::{Needed, Step};
use crate::whatif::form::{Key, Shape};
use crate::whatif::judge::{Contract, JUDGED_WITHIN, Judged, Missed, Pair};
use crate::whatif::numbers::Numbers;
use crate::whatif::rules::{Alone, Rule};
use std::collections::BTreeMap;
use time::Date;

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub key: Key,
    pub step: Step,
    pub curves: [Vec<f32>; Shape::ALL.len()],
    pub grown: [Vec<f32>; Shape::ALL.len()],
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayCells {
    pub date: Date,
    pub vix: f64,
    pub cells: Vec<Cell>,
}

impl DayCells {
    pub fn at(&self, key: Key, step: Step) -> Option<&Cell> {
        let wanted = |cell: &&Cell| (cell.key, cell.step) == (key, step);
        self.cells.iter().find(wanted)
    }
}

struct Between {
    above: usize,
    share: f64,
}

impl Between {
    fn of(nodes: &[f64], dial: f64) -> Self {
        let above = nodes
            .partition_point(|node| *node < dial)
            .clamp(1, nodes.len() - 1);
        let (low, high) = (nodes[above - 1], nodes[above]);
        Self {
            above,
            share: (dial - low) / (high - low),
        }
    }

    fn on(&self, curve: &[f64]) -> f64 {
        let (low, high) = (curve[self.above - 1], curve[self.above]);
        low + self.share * (high - low)
    }
}

struct Gathered {
    options: u32,
    curves: [Vec<f64>; Shape::ALL.len()],
    grown: [Vec<f64>; Shape::ALL.len()],
}

impl Gathered {
    fn new(numbers: &Numbers) -> Self {
        let grown = numbers.levels.len() * numbers.growths.len();
        Self {
            options: 0,
            curves: Shape::ALL.map(|_| vec![0.0; numbers.nodes.len()]),
            grown: Shape::ALL.map(|_| vec![0.0; grown]),
        }
    }

    fn add(&mut self, pair: &Pair<'_>, step: Step, numbers: &Numbers) {
        let mut curves = Shape::ALL.map(|_| vec![0.0; numbers.nodes.len()]);
        let alone = step.alone();
        for contract in pair.contracts.iter().filter(|held| makes_a_dial(held)) {
            self.options += 1;
            for (shape, curve) in Shape::ALL.into_iter().zip(&mut curves) {
                add_missed(curve, contract, (shape, alone), &numbers.nodes);
            }
        }
        let usual_days = pair.ahead.usual_days();
        for (curve, sums) in curves.iter().zip(&mut self.curves) {
            for (sum, value) in sums.iter_mut().zip(curve) {
                *sum += value;
            }
        }
        let dials = numbers.levels.iter().flat_map(|level| {
            let growths = numbers.growths.iter();
            growths.map(move |growth| level + growth * usual_days)
        });
        for (at, dial) in dials.enumerate() {
            let between = Between::of(&numbers.nodes, dial);
            for (grown, curve) in self.grown.iter_mut().zip(&curves) {
                grown[at] += between.on(curve);
            }
        }
    }

    fn mean(self, (key, step): (Key, Step)) -> Cell {
        let options = f64::from(self.options);
        let means = |sums: Vec<f64>| sums.into_iter().map(|sum| (sum / options) as f32).collect();
        Cell {
            key,
            step,
            curves: self.curves.map(means),
            grown: self.grown.map(means),
        }
    }
}

pub(super) fn makes_a_dial(contract: &Contract) -> bool {
    contract.distance <= JUDGED_WITHIN && contract.reads.are_for_every_rule()
}

pub(super) fn priced(contract: &Contract, rule: Rule) -> f64 {
    let sigma = contract.reads.sigma(rule);
    let price = sigma.and_then(|sigma| contract.premiums.at(sigma));
    price.unwrap_or(f64::NAN)
}

pub(super) fn add_missed(
    sums: &mut [f64],
    contract: &Contract,
    (shape, alone): (Shape, Alone),
    answers: &[f64],
) {
    let told = contract.reads.told(shape, alone);
    let sigma = |answer: &f64| told.map_or(f64::NAN, |told| told.at(*answer));
    let sigmas: Vec<f64> = answers.iter().map(sigma).collect();
    for (sum, price) in sums.iter_mut().zip(contract.premiums.at_each(&sigmas)) {
        *sum += (price - contract.real).abs();
    }
}

pub fn day_cells(
    day: &Judged,
    (numbers, needed): (&Numbers, &Needed),
    missed: &mut Missed,
    mut seen: impl FnMut(&Pair<'_>),
) -> DayCells {
    let year = day.day.date.year();
    let mut gathered: BTreeMap<(Key, Step), Gathered> = BTreeMap::new();
    day.each_pair(numbers.start_every, missed, |pair| {
        seen(pair);
        if pair.makes {
            for step in needed.from(year, pair.key) {
                gathered
                    .entry((pair.key, step))
                    .or_insert_with(|| Gathered::new(numbers))
                    .add(pair, step, numbers);
            }
        }
    });
    DayCells {
        date: day.day.date,
        vix: day.vix,
        cells: gathered
            .into_iter()
            .filter(|(_, held)| held.options > 0)
            .map(|(key, held)| held.mean(key))
            .collect(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/cells.rs"]
pub(crate) mod tests;

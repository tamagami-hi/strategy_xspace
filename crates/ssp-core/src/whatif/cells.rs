use crate::whatif::alone::{Needed, Step};
use crate::whatif::form::{Key, Shape};
use crate::whatif::judge::{Contract, JUDGED_WITHIN, Judged, Missed, Pair};
use crate::whatif::numbers::Numbers;
use crate::whatif::rules::{Ahead, Rule};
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

fn read(nodes: &[f64], curve: &[f64], dial: f64) -> f64 {
    let above = nodes
        .partition_point(|node| *node < dial)
        .clamp(1, nodes.len() - 1);
    let (low, high) = (nodes[above - 1], nodes[above]);
    let share = (dial - low) / (high - low);
    curve[above - 1] + share * (curve[above] - curve[above - 1])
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
        for contract in pair.contracts.iter().filter(|held| makes_a_dial(held)) {
            self.options += 1;
            for (shape, curve) in Shape::ALL.into_iter().zip(&mut curves) {
                for (sum, dial) in curve.iter_mut().zip(&numbers.nodes) {
                    let rule = shape.timed(step.alone(), *dial);
                    *sum += (priced(&pair.ahead, contract, rule) - contract.real).abs();
                }
            }
        }
        let usual_days = pair.ahead.usual_days();
        for ((curve, sums), grown) in curves.iter().zip(&mut self.curves).zip(&mut self.grown) {
            for (sum, value) in sums.iter_mut().zip(curve) {
                *sum += value;
            }
            let dials = numbers.levels.iter().flat_map(|level| {
                let growths = numbers.growths.iter();
                growths.map(move |growth| level + growth * usual_days)
            });
            for (sum, dial) in grown.iter_mut().zip(dials) {
                *sum += read(&numbers.nodes, curve, dial);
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

pub(super) fn priced(ahead: &Ahead<'_>, contract: &Contract, rule: Rule) -> f64 {
    let sigma = contract.reads.sigma(rule);
    let price = sigma.and_then(|sigma| ahead.price(contract.side, contract.strike, sigma));
    price.unwrap_or(f64::NAN)
}

pub fn day_cells(day: &Judged, numbers: &Numbers, needed: &Needed) -> DayCells {
    let year = day.day.date.year();
    let mut gathered: BTreeMap<(Key, Step), Gathered> = BTreeMap::new();
    day.each_pair(numbers.start_every, &mut Missed::new(), |pair| {
        if pair.makes {
            for step in needed.after(year, pair.key) {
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

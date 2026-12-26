use crate::whatif::cut::Cut;
use crate::whatif::growth::{AtPlaces, BELOW, Growth, PLACES, gone};

const NOTHING_TELLS_THEM_APART: f64 = 1e-9;
const A_LITTLE: f64 = 0.01;

type Table = [AtPlaces; PLACES.len()];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Grown {
    pairs: u32,
    read: [u32; PLACES.len()],
    missed: AtPlaces,
    by_a_gain: Table,
}

fn reading(now: &Cut, place: f64, smile: impl Fn(f64) -> Option<f64>) -> Option<f64> {
    let line = |heights: f64| now.drawn_at(heights * now.height, &smile);
    let money = line(0.0)?;
    Some(line(place * money)? / money - 1.0)
}

fn between(then: &Cut, now: &Cut, place: f64) -> Option<(f64, AtPlaces)> {
    let first = |x: f64| Some(then.at(x / now.height * then.height)? / then.height);
    let later = |x: f64| Some(now.at(x)? / now.height);
    let told = reading(now, place, first)?;
    let missed = reading(now, place, later)? - told;
    let mut by_a_gain = AtPlaces::default();
    for (by, one) in by_a_gain.iter_mut().zip(Growth::ONE_AT_A_PLACE) {
        let grown = |x: f64| Some(first(x)? + A_LITTLE * one.above(x / now.height, 1.0));
        *by = (reading(now, place, grown)? - told) / A_LITTLE;
    }
    Some((missed, by_a_gain))
}

impl Grown {
    pub fn add(&mut self, then: &Cut, now: &Cut) {
        if between(then, now, 0.0).is_none() {
            return;
        }
        self.pairs += 1;
        let passed = gone(now.moment.tau) - gone(then.moment.tau);
        for (at, place) in PLACES.into_iter().enumerate() {
            let Some((missed, by_a_gain)) = between(then, now, place) else {
                continue;
            };
            self.read[at] += 1;
            self.missed[at] += missed;
            for (sum, by) in self.by_a_gain[at].iter_mut().zip(by_a_gain) {
                *sum += passed * by;
            }
        }
    }

    pub fn reaches(&self, place: usize) -> bool {
        self.read[place] > 0
    }
}

pub fn gains<'a>(days: impl Iterator<Item = (f64, &'a Grown)>) -> [Option<f64>; PLACES.len()] {
    let mut reached = [false; PLACES.len()];
    let (mut missed, mut by_a_gain): (AtPlaces, Table) = Default::default();
    for (count, day) in days.filter(|(count, day)| *count > 0.0 && day.pairs > 0) {
        let share = count / f64::from(day.pairs);
        for place in 0..PLACES.len() {
            reached[place] |= day.reaches(place);
            missed[place] += share * day.missed[place];
            for (sum, gained) in by_a_gain[place].iter_mut().zip(day.by_a_gain[place]) {
                *sum += share * gained;
            }
        }
    }
    let first = reached.iter().position(|reached| *reached);
    let last = reached.iter().rposition(|reached| *reached);
    let Some((first, last)) = first.zip(last).filter(|of| of.0 < BELOW && of.1 >= BELOW) else {
        return [None; PLACES.len()];
    };
    let row = |place: usize| {
        let mut row = vec![0.0; last - first + 2];
        for (of, gained) in by_a_gain[place].iter().enumerate() {
            row[of.clamp(first, last) - first] += gained;
        }
        row[last - first + 1] = missed[place];
        row
    };
    let found = solved((first..=last).map(row).collect());
    std::array::from_fn(|place| found.as_ref()?.get(place.checked_sub(first)?).copied())
}

fn solved(mut rows: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let unknown = rows.len();
    let sizes = rows.iter().flat_map(|row| &row[..unknown]);
    let largest = sizes.fold(0.0, |most: f64, value| most.max(value.abs()));
    for at in 0..unknown {
        let size = |row: &usize| rows[*row][at].abs();
        let lead = (at..unknown).max_by(|a, b| size(a).total_cmp(&size(b)))?;
        rows.swap(at, lead);
        let lead = rows[at].clone();
        if lead[at].abs() <= NOTHING_TELLS_THEM_APART * largest {
            return None;
        }
        for (_, row) in rows.iter_mut().enumerate().filter(|(row, _)| *row != at) {
            let times = row[at] / lead[at];
            for (value, lead) in row.iter_mut().zip(&lead) {
                *value -= times * lead;
            }
        }
    }
    let found = rows.iter().enumerate();
    Some(found.map(|(at, row)| row[unknown] / row[at]).collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/grown.rs"]
pub(crate) mod tests;

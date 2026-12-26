use crate::whatif::cut::Cut;
use crate::whatif::decay::NEAR;
use crate::whatif::growth::{AtPlaces, Growth, PLACES, gone};
use crate::whatif::redraw::{SEED, drawn, middle_90};

const BELOW: usize = PLACES.len() / 2;
const ONE_MOVE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Line {
    smiles: f64,
    gone: f64,
    above: f64,
    spread: f64,
    along: f64,
}

impl Line {
    fn add(&mut self, gone: f64, above: f64) {
        self.smiles += 1.0;
        let (off, up) = (gone - self.gone, above - self.above);
        self.gone += off / self.smiles;
        self.above += up / self.smiles;
        self.spread += off * (gone - self.gone);
        self.along += off * (above - self.above);
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SmilesOfDay([Line; PLACES.len()]);

impl SmilesOfDay {
    pub fn add(&mut self, cut: &Cut) {
        for (line, place) in self.0.iter_mut().zip(PLACES) {
            if let Some(sigma) = cut.at(place * cut.height) {
                line.add(gone(cut.moment.tau), sigma / cut.height - 1.0);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Usual {
    pub growth: [Growth; NEAR.len()],
    pub ranges: [Option<[f64; 2]>; PLACES.len()],
    pub days: [usize; PLACES.len()],
}

pub type NearDay<'a> = (usize, &'a SmilesOfDay);

fn gain(days: &[NearDay<'_>], place: usize, count: impl Fn(usize) -> f64) -> Option<f64> {
    let sums = days.iter().enumerate().map(|(at, (_, day))| {
        let line = day.0[place];
        (count(at) * line.along, count(at) * line.spread)
    });
    let (along, spread) = sums.fold((0.0, 0.0), |all, one| (all.0 + one.0, all.1 + one.1));
    (spread > 0.0).then(|| along / spread)
}

fn level(days: &[NearDay<'_>], (left, place): (usize, usize), gain: f64) -> Option<f64> {
    let held = days.iter().filter(|(days_left, _)| *days_left == left);
    let lines = held.map(|(_, day)| day.0[place]);
    let levels = lines
        .filter(|line| line.smiles > 0.0)
        .map(|line| line.above - gain * line.gone);
    let (count, sum) = levels.fold((0.0, 0.0), |(count, sum), level| (count + 1.0, sum + level));
    (count > 0.0).then(|| sum / count)
}

pub fn gains(days: &[NearDay<'_>]) -> [Option<f64>; PLACES.len()] {
    std::array::from_fn(|place| gain(days, place, |_| 1.0))
}

pub fn usual(days: &[NearDay<'_>], redraws: usize, seed: u64) -> Option<Usual> {
    let read = |place: usize| {
        let gain = gain(days, place, |_| 1.0)?;
        let [today, one] = NEAR.map(|left| level(days, (left, place), gain));
        Some((gain, [today?, one?]))
    };
    let mut found: [Option<(f64, [f64; NEAR.len()])>; PLACES.len()] = std::array::from_fn(read);
    let reaches = |place: &usize| PLACES[*place].abs() <= ONE_MOVE;
    if (0..PLACES.len())
        .filter(reaches)
        .any(|place| found[place].is_none())
    {
        return None;
    }
    for place in (0..BELOW).rev() {
        found[place] = found[place].or(found[(place + 1).min(BELOW - 1)]);
    }
    for place in BELOW..PLACES.len() {
        found[place] = found[place].or(found[(place - 1).max(BELOW)]);
    }
    let gain_at: AtPlaces = found.map(|held| held.map_or(0.0, |(gain, _)| gain));
    let growth = NEAR.map(|left| Growth {
        level: found.map(|held| held.map_or(0.0, |(_, level)| level[left])),
        gain: gain_at,
    });
    let mut again: [Vec<f64>; PLACES.len()] = Default::default();
    drawn(days.len(), redraws, SEED ^ seed, |counts| {
        for (place, again) in again.iter_mut().enumerate() {
            again.extend(gain(days, place, |at| f64::from(counts[at])));
        }
    });
    let days = std::array::from_fn(|place| {
        let held = days.iter().filter(|(_, day)| day.0[place].smiles > 0.0);
        held.count()
    });
    Some(Usual {
        growth,
        ranges: again.map(middle_90),
        days,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/usual.rs"]
mod tests;

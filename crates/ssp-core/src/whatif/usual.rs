use crate::whatif::cut::Cut;
use crate::whatif::decay::NEAR;
use crate::whatif::grown::{Grown, gains};
use crate::whatif::growth::{AtPlaces, BELOW, Growth, PLACES, gone};
use crate::whatif::redraw::{SEED, drawn, middle_90};

const ONE_MOVE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Line {
    smiles: f64,
    gone: f64,
    above: f64,
}

impl Line {
    fn add(&mut self, gone: f64, above: f64) {
        self.smiles += 1.0;
        self.gone += (gone - self.gone) / self.smiles;
        self.above += (above - self.above) / self.smiles;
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
pub struct Usual<const KINDS: usize = { NEAR.len() }> {
    pub growth: [Growth; KINDS],
    pub ranges: [Option<[f64; 2]>; PLACES.len()],
    pub days: [usize; PLACES.len()],
}

#[derive(Debug, Clone, Copy)]
pub struct NearDay<'a> {
    pub kind: usize,
    pub smiles: &'a SmilesOfDay,
    pub grown: &'a Grown,
}

fn level(days: &[NearDay<'_>], (kind, place): (usize, usize), gain: f64) -> Option<f64> {
    let held = days.iter().filter(|day| day.kind == kind);
    let lines = held.map(|day| day.smiles.0[place]);
    let levels = lines
        .filter(|line| line.smiles > 0.0)
        .map(|line| line.above - gain * line.gone);
    let (count, sum) = levels.fold((0.0, 0.0), |(count, sum), level| (count + 1.0, sum + level));
    (count > 0.0).then(|| sum / count)
}

pub fn usual(days: &[NearDay<'_>], redraws: usize, seed: u64) -> Option<Usual> {
    usual_of(days, redraws, seed)
}

pub fn usual_of<const KINDS: usize>(
    days: &[NearDay<'_>],
    redraws: usize,
    seed: u64,
) -> Option<Usual<KINDS>> {
    let gained = gains(days.iter().map(|day| (1.0, day.grown)));
    let read = |place: usize| {
        let gain = gained[place]?;
        let levels: Vec<f64> = (0..KINDS)
            .filter_map(|kind| level(days, (kind, place), gain))
            .collect();
        Some((gain, <[f64; KINDS]>::try_from(levels).ok()?))
    };
    let mut found: [Option<(f64, [f64; KINDS])>; PLACES.len()] = std::array::from_fn(read);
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
    let growth = std::array::from_fn(|kind| Growth {
        level: found.map(|held| held.map_or(0.0, |(_, level)| level[kind])),
        gain: gain_at,
    });
    let mut again: [Vec<f64>; PLACES.len()] = Default::default();
    drawn(days.len(), redraws, SEED ^ seed, |counts| {
        let days = days.iter().zip(counts);
        let gained = gains(days.map(|(day, count)| (f64::from(*count), day.grown)));
        for (again, gained) in again.iter_mut().zip(gained) {
            again.extend(gained);
        }
    });
    let days = std::array::from_fn(|place| {
        let held = days.iter().filter(|day| day.grown.reaches(place));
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
pub(crate) mod tests;

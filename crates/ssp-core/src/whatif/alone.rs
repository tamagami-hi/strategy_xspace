use crate::whatif::form::{After, Group, Key, Shape};
use crate::whatif::numbers::Numbers;
use crate::whatif::rules::{Alone, Rule, TIMES};
use crate::whatif::times::Times;
use std::collections::BTreeMap;

const DRIFTS_IN_ONE: f64 = 10.0;
const EVERY_OTHER: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Step {
    pub time: usize,
    pub drift: i32,
}

impl Step {
    pub fn alone(self) -> Alone {
        Alone {
            time: TIMES[self.time],
            drift: f64::from(self.drift) / DRIFTS_IN_ONE,
        }
    }
}

pub(super) fn places() -> impl Iterator<Item = (After, Group)> {
    let groups = |after| Group::ALL.into_iter().map(move |group| (after, group));
    After::ALL.into_iter().flat_map(groups)
}

pub(super) fn place(after: After, group: Group) -> usize {
    after as usize * Group::ALL.len() + group as usize
}

#[derive(Debug, Clone, PartialEq)]
pub struct Needed(Vec<BTreeMap<Step, i32>>);

impl Needed {
    pub fn by(years: &[Times]) -> Self {
        let of = |(after, group)| {
            let mut last = BTreeMap::new();
            for times in years {
                if let Some(made) = times.at(after, group) {
                    let year = last.entry(made.step).or_insert(times.year);
                    *year = times.year.max(*year);
                }
            }
            last
        };
        Self(places().map(of).collect())
    }

    pub fn after(&self, year: i32, key: Key) -> impl Iterator<Item = Step> {
        let steps = self.0[place(key.after, key.group)].iter();
        let later = steps.filter(move |(_, last)| **last > year);
        later.map(|(step, _)| *step)
    }
}

pub fn drifts(numbers: &Numbers) -> Vec<f64> {
    let each = -numbers.drifts..=numbers.drifts;
    each.map(|drift| Step { time: 0, drift }.alone().drift)
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Candidate {
    pub(super) step: Step,
    pub(super) shape: Shape,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tried(Vec<Vec<Candidate>>);

impl Tried {
    pub fn drifts_after(numbers: &Numbers, wanted: &[After]) -> Self {
        let Self(every) = Self::drifts(numbers);
        let of = |((after, _), tried)| match wanted.contains(&after) {
            true => tried,
            false => Vec::new(),
        };
        Self(places().zip(every).map(of).collect())
    }

    pub fn drifts(numbers: &Numbers) -> Self {
        let from_nothing = (0..=numbers.drifts).flat_map(|size| [size, -size]);
        let of = |drift| {
            let times = (0..TIMES.len()).step_by(EVERY_OTHER);
            times.map(move |time| Candidate {
                step: Step { time, drift },
                shape: Shape::Slope,
            })
        };
        let every: Vec<Candidate> = from_nothing.skip(1).flat_map(of).collect();
        Self(vec![every; places().count()])
    }

    pub fn times(first: &Needed) -> Self {
        let of = |steps: &BTreeMap<Step, i32>| {
            let mut drifts: Vec<i32> = steps.keys().map(|step| step.drift).collect();
            drifts.sort_unstable();
            drifts.dedup();
            let steps = drifts
                .into_iter()
                .flat_map(|drift| (0..TIMES.len()).map(move |time| Step { time, drift }));
            steps
                .flat_map(|step| Shape::ALL.map(|shape| Candidate { step, shape }))
                .collect()
        };
        Self(first.0.iter().map(of).collect())
    }

    pub(super) fn at(&self, after: After, group: Group) -> &[Candidate] {
        &self.0[place(after, group)]
    }

    pub(super) fn rules(&self, key: Key, numbers: &Numbers) -> Vec<Rule> {
        let answers = &numbers.coarse;
        let of = |held: &Candidate| {
            let (alone, shape) = (held.step.alone(), held.shape);
            answers
                .iter()
                .map(move |answer| shape.timed(alone, *answer))
        };
        self.at(key.after, key.group).iter().flat_map(of).collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/alone.rs"]
mod tests;

use crate::whatif::bends::BENDS_IN_ONE;
use crate::whatif::bends_read::{Bends, NO_BENDS};
use crate::whatif::form::{After, Group, Key, Shape};
use crate::whatif::numbers::Numbers;
use crate::whatif::rules::{Alone, Rule, TIMES};
use crate::whatif::times::Times;
use std::collections::{BTreeMap, BTreeSet};

const DRIFTS_IN_ONE: f64 = 100.0;
pub(super) const DRIFTS_APART: i32 = 10;
const EVERY_OTHER: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Step {
    pub time: usize,
    pub drift: i32,
    pub bend: Option<i32>,
}

impl Step {
    pub fn alone(self) -> Alone {
        Alone {
            time: TIMES[self.time],
            drift: f64::from(self.drift) / DRIFTS_IN_ONE,
            bend: self.bend.map(|bend| f64::from(bend) / BENDS_IN_ONE),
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

    pub fn from(&self, year: i32, key: Key) -> impl Iterator<Item = Step> {
        let steps = self.0[place(key.after, key.group)].iter();
        let since = steps.filter(move |(_, last)| **last >= year);
        since.map(|(step, _)| *step)
    }
}

pub fn drifts(numbers: &Numbers) -> Vec<f64> {
    let each = (-numbers.drifts..=numbers.drifts).map(|size| size * DRIFTS_APART);
    let of = |drift| Step {
        time: 0,
        drift,
        bend: None,
    };
    each.map(|drift| of(drift).alone().drift).collect()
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
        Self::drifts_with(numbers, &NO_BENDS)
    }

    pub fn drifts_with(numbers: &Numbers, bends: &Bends) -> Self {
        let sizes = (0..=numbers.drifts).map(|size| size * DRIFTS_APART);
        let from_nothing = sizes.flat_map(|size| [size, -size]);
        let of = |group: Group| {
            let times = (0..TIMES.len()).step_by(EVERY_OTHER);
            let times = times.map(|time| (time, None));
            let bends = bends.tried().filter(|_| group.is_marked());
            let kept: Vec<(usize, Option<i32>)> =
                times.chain(bends.map(|bend| (0, Some(bend)))).collect();
            let drifts = from_nothing.clone().skip(1);
            let each = drifts.flat_map(|drift| {
                kept.iter().map(move |(time, bend)| Candidate {
                    step: Step {
                        time: *time,
                        drift,
                        bend: *bend,
                    },
                    shape: Shape::Slope,
                })
            });
            each.collect::<Vec<Candidate>>()
        };
        Self(places().map(|(_, group)| of(group)).collect())
    }

    pub fn times(first: &Needed) -> Self {
        let of = |steps: &BTreeMap<Step, i32>| {
            let (bent, timed): (Vec<Step>, Vec<Step>) =
                steps.keys().copied().partition(|step| step.bend.is_some());
            let mut drifts: Vec<i32> = timed.iter().map(|step| step.drift).collect();
            drifts.sort_unstable();
            drifts.dedup();
            let timed = drifts.into_iter().flat_map(|drift| {
                (0..TIMES.len()).map(move |time| Step {
                    time,
                    drift,
                    bend: None,
                })
            });
            timed
                .chain(bent)
                .flat_map(|step| Shape::ALL.map(|shape| Candidate { step, shape }))
                .collect()
        };
        Self(first.0.iter().map(of).collect())
    }

    pub fn closer(second: &Needed, numbers: &Numbers) -> Self {
        let edge = numbers.drifts * DRIFTS_APART;
        let of = |steps: &BTreeMap<Step, i32>| {
            let beside = steps.keys().flat_map(|step| {
                let between = 1 - DRIFTS_APART..DRIFTS_APART;
                let drifts = between.map(|more| step.drift + more);
                let inside = drifts.filter(|drift| drift.abs() <= edge);
                inside.map(|drift| Step { drift, ..*step })
            });
            let each: BTreeSet<Step> = beside.collect();
            let each = each.into_iter();
            each.flat_map(|step| Shape::ALL.map(|shape| Candidate { step, shape }))
                .collect()
        };
        Self(second.0.iter().map(of).collect())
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

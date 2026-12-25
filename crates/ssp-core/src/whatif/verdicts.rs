use crate::whatif::decay::{DecayOfDay, NEAR, Part, RULES, Strikes, Sums};
use crate::whatif::redraw::{SEED, drawn, middle_90};

pub const WITHIN: f64 = 0.10;
const MOVES: usize = 0;
const KEEPS: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Trusted,
    Failed,
    NotKnown,
}

impl Outcome {
    pub fn of(ratio: Option<f64>, range: Option<[f64; 2]>) -> Self {
        let Some((ratio, [low, high])) = ratio.zip(range) else {
            return Self::NotKnown;
        };
        match (low < -WITHIN && high > WITHIN, ratio.abs() <= WITHIN) {
            (true, _) => Self::NotKnown,
            (_, true) => Self::Trusted,
            (_, false) => Self::Failed,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Trusted => "trusted",
            Self::Failed => "failed",
            Self::NotKnown => "not_known",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub days_left: usize,
    pub part: Part,
    pub strikes: Strikes,
    pub rule: usize,
    pub days: usize,
    pub options: u32,
    pub ratio: Option<f64>,
    pub range: Option<[f64; 2]>,
    pub share: Option<f64>,
    pub as_traded: Option<f64>,
    pub movement: Option<f64>,
    pub on_falls: Option<f64>,
    pub on_rises: Option<f64>,
    pub lean: Option<f64>,
    pub outcome: Outcome,
}

pub fn verdicts(days: &[DecayOfDay], redraws: usize) -> Vec<Verdict> {
    let mut found = Vec::new();
    for days_left in NEAR {
        for part in Part::ALL {
            for strikes in Strikes::ALL {
                let near = days.iter().filter(|day| day.days_left == days_left);
                let held = near.filter_map(|day| day.parts.get(&(part, strikes)));
                let held: Vec<Sums> = held.copied().collect();
                let seed = SEED ^ (found.len() / RULES.len()) as u64;
                for rule in 0..RULES.len() {
                    let of = Shown { held: &held, rule };
                    let (ratio, range) = (of.ratio(), of.range(redraws, seed));
                    let time: f64 = held.iter().map(|sums| sums.time[rule]).sum();
                    let value: f64 = held.iter().map(|sums| sums.time_value).sum();
                    let moves: f64 = held.iter().map(|sums| sums.movement).sum();
                    found.push(Verdict {
                        days_left,
                        part,
                        strikes,
                        rule,
                        days: held.len(),
                        options: held.iter().map(|sums| sums.options).sum(),
                        ratio,
                        range,
                        share: (value > 0.0).then(|| time / value),
                        as_traded: of.over_time(|sums| sums.as_traded[rule], |_| true),
                        movement: (!held.is_empty()).then(|| moves / held.len() as f64),
                        on_falls: of
                            .over_time(|sums| sums.errors[rule], |sums| sums.movement < 0.0),
                        on_rises: of
                            .over_time(|sums| sums.errors[rule], |sums| sums.movement >= 0.0),
                        lean: (rule == MOVES)
                            .then(|| of.over_time(|sums| sums.lean, |_| true))
                            .flatten(),
                        outcome: Outcome::of(ratio, range),
                    });
                }
            }
        }
    }
    found
}

struct Shown<'a> {
    held: &'a [Sums],
    rule: usize,
}

impl Shown<'_> {
    fn over_time(&self, what: impl Fn(&Sums) -> f64, days: impl Fn(&Sums) -> bool) -> Option<f64> {
        let held = self.held.iter().filter(|sums| days(sums));
        let (all, time) = held.fold((0.0, 0.0), |(all, time), sums| {
            (all + what(sums), time + sums.time[self.rule])
        });
        (time > 0.0).then(|| all / time)
    }

    fn ratio(&self) -> Option<f64> {
        self.over_time(|sums| sums.errors[self.rule], |_| true)
    }

    fn range(&self, redraws: usize, seed: u64) -> Option<[f64; 2]> {
        let mut ratios = Vec::new();
        drawn(self.held.len(), redraws, seed, |counts| {
            let (mut errors, mut time) = (0.0, 0.0);
            for (sums, count) in self.held.iter().zip(counts) {
                errors += f64::from(*count) * sums.errors[self.rule];
                time += f64::from(*count) * sums.time[self.rule];
            }
            ratios.extend((time > 0.0).then(|| errors / time));
        });
        middle_90(ratios)
    }
}

pub fn rule_used(found: &[Verdict]) -> &'static str {
    let off = |of: &Verdict, rule: usize| {
        let mut held = found.iter().filter(|other| other.rule == rule);
        let same = |other: &&Verdict| {
            (other.days_left, other.part, other.strikes) == (of.days_left, of.part, of.strikes)
        };
        held.find(same)?.ratio.map(f64::abs)
    };
    let mut further = found
        .iter()
        .filter(|of| of.strikes == Strikes::FurtherOut && of.rule == MOVES);
    let nearer = |of: &Verdict| {
        let both = off(of, KEEPS).zip(off(of, MOVES));
        both.is_some_and(|(keeps, moves)| keeps < moves)
    };
    let keeps = further.clone().next().is_some() && further.all(nearer);
    RULES[if keeps { KEEPS } else { MOVES }].0
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/verdicts.rs"]
mod tests;

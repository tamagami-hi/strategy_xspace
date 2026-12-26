use crate::whatif::back::{Days, Moved};
use crate::whatif::decay::{Cells, DecayOfDay, NEAR, Part};
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::span::{Pair, RULES, Strikes, Sums};

pub const WITHIN: f64 = 0.10;
pub const REACHES_AT_MOST: f64 = 0.20;
const MOVES: usize = 0;
const KEEPS: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Trusted,
    Failed,
    NotKnown,
}

impl Outcome {
    pub fn of(off_by: Option<f64>, range: Option<[f64; 2]>) -> Self {
        let Some((off_by, [low, high])) = off_by.zip(range) else {
            return Self::NotKnown;
        };
        let holds_nothing = low <= 0.0 && high >= 0.0;
        let past_both = low <= -WITHIN && high >= WITHIN;
        let is_loose = past_both || low < -REACHES_AT_MOST || high > REACHES_AT_MOST;
        match (off_by.abs() <= WITHIN, is_loose, holds_nothing) {
            (true, false, _) => Self::Trusted,
            (false, _, false) => Self::Failed,
            _ => Self::NotKnown,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figure {
    pub off_by: Option<f64>,
    pub range: Option<[f64; 2]>,
    pub outcome: Outcome,
}

impl Figure {
    pub fn of(off_by: Option<f64>, drawn: Vec<f64>) -> Self {
        let range = middle_90(drawn);
        Self {
            off_by,
            range,
            outcome: Outcome::of(off_by, range),
        }
    }

    pub fn is_trusted(&self) -> bool {
        self.outcome == Outcome::Trusted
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
    pub over_many_days: Figure,
    pub back_where_it_was: Figure,
    pub a_fall_adds: Option<f64>,
    pub a_rise_adds: Option<f64>,
    pub share: Option<f64>,
    pub traded: u32,
    pub as_traded: Option<f64>,
    pub movement: Option<f64>,
    pub on_falls: Option<f64>,
    pub on_rises: Option<f64>,
    pub lean: Option<f64>,
}

pub fn verdicts(
    days: &[DecayOfDay],
    of_day: impl Fn(&DecayOfDay) -> &Cells,
    redraws: usize,
) -> Vec<Verdict> {
    let mut found = Vec::new();
    for days_left in NEAR {
        for part in Part::judged(days_left).iter().copied() {
            for strikes in Strikes::ALL {
                let near = days.iter().filter(|day| day.days_left == days_left);
                let held = near.filter_map(|day| of_day(day).get(&(part, strikes)));
                let held: Vec<Sums> = held.copied().collect();
                let seed = SEED ^ (found.len() / RULES.len()) as u64;
                for rule in 0..RULES.len() {
                    let of = Shown { held: &held, rule };
                    let [over_many_days, back_where_it_was] = of.figures(redraws, seed);
                    let answer = of.moved(|_| 1.0).back();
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
                        over_many_days,
                        back_where_it_was,
                        a_fall_adds: answer.map(|found| found.a_fall_adds),
                        a_rise_adds: answer.map(|found| found.a_rise_adds),
                        share: (value > 0.0).then(|| time / value),
                        traded: held.iter().map(|sums| sums.traded.options).sum(),
                        as_traded: of.as_traded(),
                        movement: (!held.is_empty()).then(|| moves / held.len() as f64),
                        on_falls: of
                            .over_the_clock(|sums| sums.errors[rule], |sums| sums.movement < 0.0),
                        on_rises: of
                            .over_the_clock(|sums| sums.errors[rule], |sums| sums.movement >= 0.0),
                        lean: (rule == MOVES)
                            .then(|| of.over_the_clock(|sums| sums.lean, |_| true))
                            .flatten(),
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
    fn over_the_clock(
        &self,
        what: impl Fn(&Sums) -> f64,
        days: impl Fn(&Sums) -> bool,
    ) -> Option<f64> {
        let held = self.held.iter().filter(|sums| days(sums));
        let (all, clock) = held.fold((0.0, 0.0), |(all, clock), sums| {
            (all + what(sums), clock + sums.clock[self.rule])
        });
        (clock > 0.0).then(|| all / clock)
    }

    fn as_traded(&self) -> Option<f64> {
        let sum = |part: fn(&Sums) -> Pair<f64>| -> f64 {
            self.held.iter().map(|sums| part(sums)[self.rule]).sum()
        };
        let clock = sum(|sums| sums.traded.clock);
        (clock > 0.0).then(|| sum(|sums| sums.traded.errors) / clock)
    }

    fn moved(&self, count: impl Fn(usize) -> f64) -> Days {
        let mut all = Days::default();
        for (at, sums) in self.held.iter().enumerate() {
            let day = Moved {
                heights: sums.heights,
                errors: sums.errors[self.rule],
                clock: sums.clock[self.rule],
            };
            all.add(count(at), &day);
        }
        all
    }

    fn figures(&self, redraws: usize, seed: u64) -> [Figure; 2] {
        let read = |days: Days| [days.over_all(), days.back().map(|found| found.off_by)];
        let mut ranges = [Vec::new(), Vec::new()];
        drawn(self.held.len(), redraws, seed, |counts| {
            let found = read(self.moved(|at| f64::from(counts[at])));
            for (range, off_by) in ranges.iter_mut().zip(found) {
                range.extend(off_by);
            }
        });
        let [many, rest] = ranges;
        let [over_many_days, back_where_it_was] = read(self.moved(|_| 1.0));
        [
            Figure::of(over_many_days, many),
            Figure::of(back_where_it_was, rest),
        ]
    }
}

pub fn rule_used(found: &[Verdict]) -> usize {
    let off = |of: &Verdict, rule: usize| {
        let mut held = found.iter().filter(|other| other.rule == rule);
        let same = |other: &&Verdict| {
            (other.days_left, other.part, other.strikes) == (of.days_left, of.part, of.strikes)
        };
        held.find(same)?.back_where_it_was.off_by.map(f64::abs)
    };
    let mut further = found
        .iter()
        .filter(|of| of.strikes == Strikes::FurtherOut && of.rule == MOVES);
    let nearer = |of: &Verdict| {
        let both = off(of, KEEPS).zip(off(of, MOVES));
        both.is_some_and(|(keeps, moves)| keeps < moves)
    };
    let keeps = further.clone().next().is_some() && further.all(nearer);
    if keeps { KEEPS } else { MOVES }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/verdicts.rs"]
mod tests;

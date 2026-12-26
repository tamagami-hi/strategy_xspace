use crate::whatif::decay::{Cells, DecayOfDay, Part};
use crate::whatif::decay_report::figure;
use crate::whatif::redraw::{SEED, drawn};
use crate::whatif::span::{RULES, Strikes, Sums};
use crate::whatif::verdicts::{Figure, Verdict, rule_used, verdicts};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const NEARER_IN: f64 = 0.95;
const LOOKS: usize = 3;
const ASKED: [Part; 2] = [Part::Morning, Part::Day];
const FURTHER: usize = 0x10;
const ABOUT: &str = "the first try, the clock alone, with what the usual smile gains as the time \
    left runs out and without it, on the same options, all else the same. The parts from 15:00 on \
    and over the night keep the rule without it. Judged by over_many_days with the rule in use: \
    passed where further out both the expiry day's morning and the day before are trusted, no part \
    that is trusted without the gain is lost, and in 0.95 of the redraws or more the miss is \
    nearer nothing with the gain than without it, in each of those two and in the four further-out \
    parts together; failed otherwise. This is one half of the question; whether single predictions \
    get worse is said by check whatif measure --bends, under beside_the_rule_named. looks: how \
    often these parts were judged on these days, this time included. times_the_gain: so many times \
    as large the gain would have to be for nothing to be missed, taken along a straight line; it \
    judges nothing";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judged {
    Passed,
    Failed,
    NotRead,
}

impl Judged {
    pub fn name(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::NotRead => "not_read",
        }
    }
}

type Miss = (f64, f64);

fn over(sums: impl Iterator<Item = Miss>) -> Option<f64> {
    let (errors, clock) = sums.fold((0.0, 0.0), |all, one| (all.0 + one.0, all.1 + one.1));
    (clock > 0.0).then(|| errors / clock)
}

fn nearer_in(days: &[[Miss; 2]], redraws: usize, seed: u64) -> Option<f64> {
    let mut nearer = 0_usize;
    drawn(days.len(), redraws, SEED ^ seed, |counts| {
        let [without, with] = [0, 1].map(|at| {
            let days = days.iter().zip(counts);
            over(days.map(|(day, count)| {
                let (errors, clock) = day[at];
                (f64::from(*count) * errors, f64::from(*count) * clock)
            }))
        });
        let is_nearer = without
            .zip(with)
            .is_some_and(|(without, with)| with.abs() < without.abs());
        nearer += usize::from(is_nearer);
    });
    (!days.is_empty() && redraws > 0).then(|| nearer as f64 / redraws as f64)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bent {
    pub without: Verdict,
    pub with: Verdict,
    pub nearer_in: Option<f64>,
    pub years: BTreeMap<i32, (usize, [Option<f64>; 2])>,
}

impl Bent {
    fn is_asked(&self) -> bool {
        self.with.strikes == Strikes::FurtherOut && ASKED.contains(&self.with.part)
    }

    fn figures(&self) -> [&Figure; 2] {
        [&self.without.over_many_days, &self.with.over_many_days]
    }

    fn times_the_gain(&self) -> Option<f64> {
        let [without, with] = self.figures().map(|figure| figure.off_by);
        let times = without? / (without? - with?);
        times.is_finite().then_some(times)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InTime {
    pub rule: usize,
    pub parts: Vec<Bent>,
    pub together: ([Option<f64>; 2], Option<f64>),
}

impl InTime {
    pub fn judged(&self) -> Judged {
        let is_nearer = |share: Option<f64>| share.is_some_and(|share| share >= NEARER_IN);
        let asked = || self.parts.iter().filter(|part| part.is_asked());
        if asked().count() < ASKED.len() || asked().any(|part| part.with.days == 0) {
            return Judged::NotRead;
        }
        let gained =
            asked().all(|part| part.figures()[1].is_trusted() && is_nearer(part.nearer_in));
        let lost = self.parts.iter().map(Bent::figures);
        let lost = lost.filter(|[without, with]| without.is_trusted() && !with.is_trusted());
        match gained && lost.count() == 0 && is_nearer(self.together.1) {
            true => Judged::Passed,
            false => Judged::Failed,
        }
    }
}

pub fn in_time(days: &[DecayOfDay], redraws: usize) -> InTime {
    let rule = rule_used(&verdicts(days, |day| &day.parts, redraws));
    in_time_by(rule, days, redraws)
}

pub fn in_time_by(rule: usize, days: &[DecayOfDay], redraws: usize) -> InTime {
    let miss = |sums: &Sums| (sums.errors[rule], sums.clock[rule]);
    let tried: [fn(&DecayOfDay) -> &Cells; 2] = [|day| &day.on_the_same, |day| &day.bent];
    let [without, with] = tried.map(|cells| {
        let found = verdicts(days, cells, redraws).into_iter();
        found.filter(|part| part.rule == rule && part.part.is_by_day())
    });
    let parts = without.zip(with).enumerate().map(|(at, (without, with))| {
        let place = (with.part, with.strikes);
        let near = days.iter().filter(|day| day.days_left == with.days_left);
        let held = near.filter_map(|day| {
            let [without, with] = tried.map(|cells| cells(day).get(&place));
            Some((day.date.year(), [miss(without?), miss(with?)]))
        });
        let held: Vec<(i32, [Miss; 2])> = held.collect();
        let mut years: BTreeMap<i32, Vec<[Miss; 2]>> = BTreeMap::new();
        for (year, day) in &held {
            years.entry(*year).or_default().push(*day);
        }
        let all: Vec<[Miss; 2]> = held.iter().map(|(_, day)| *day).collect();
        let both = |days: &[[Miss; 2]]| [0, 1].map(|at| over(days.iter().map(|day| day[at])));
        Bent {
            without,
            with,
            nearer_in: nearer_in(&all, redraws, at as u64),
            years: years
                .into_iter()
                .map(|(year, days)| (year, (days.len(), both(&days))))
                .collect(),
        }
    });
    let together = days.iter().filter_map(|day| {
        let sums = tried.map(|cells| {
            let further = cells(day).iter();
            let further = further.filter(|((_, strikes), _)| *strikes == Strikes::FurtherOut);
            further
                .map(|(_, sums)| miss(sums))
                .fold((0.0, 0.0), |all, one| (all.0 + one.0, all.1 + one.1))
        });
        (sums[1].1 > 0.0).then_some(sums)
    });
    let together: Vec<[Miss; 2]> = together.collect();
    let off_by = [0, 1].map(|at| over(together.iter().map(|day| day[at])));
    InTime {
        rule,
        parts: parts.collect(),
        together: (off_by, nearer_in(&together, redraws, FURTHER as u64)),
    }
}

pub fn in_time_json(found: &InTime) -> Value {
    let parts = found.parts.iter().map(|part| {
        let [without, with] = [&part.without, &part.with];
        let years = part.years.iter().map(|(year, (days, off_by))| {
            json!({
                "year": year,
                "days": days,
                "without": off_by[0],
                "with": off_by[1],
            })
        });
        json!({
            "days_left": with.days_left,
            "part": with.part.name(),
            "strikes": with.strikes.name(),
            "days": with.days,
            "options": with.options,
            "over_many_days": {
                "without": figure(&without.over_many_days),
                "with": figure(&with.over_many_days),
            },
            "back_where_it_was": {
                "without": figure(&without.back_where_it_was),
                "with": figure(&with.back_where_it_was),
            },
            "nearer_in": part.nearer_in,
            "times_the_gain": part.times_the_gain(),
            "years": years.collect::<Vec<Value>>(),
        })
    });
    let ([without, with], nearer_in) = found.together;
    json!({
        "about": ABOUT,
        "looks": LOOKS,
        "rule": RULES[found.rule],
        "answer": found.judged().name(),
        "parts": parts.collect::<Vec<Value>>(),
        "further_out_together": {
            "without": without,
            "with": with,
            "nearer_in": nearer_in,
        },
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bends_in_time.rs"]
pub(crate) mod tests;

use crate::whatif::decay::{DecayOfDay, NEAR, Part};
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::span::{RULES, Strikes, Sums};
use crate::whatif::verdicts::{rule_used, verdicts};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::Date;

const ABOUT: &str = "the clock that chooses its memory beside the one that counts every past day \
    alike, on the same days and options; of the days on which the two say something different, \
    miss_less_by is the part of the squared miss, each day's by its options' time value, that the \
    choosing clock takes away; nearer or further: its range lies on one side of nothing; \
    not_known: it holds nothing; real_less_predicted_over_time names the choosing clock first";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Against {
    Nearer,
    Further,
    NotKnown,
}

impl Against {
    fn of(range: Option<[f64; 2]>) -> Self {
        match range {
            Some([low, _]) if low > 0.0 => Self::Nearer,
            Some([_, high]) if high < 0.0 => Self::Further,
            _ => Self::NotKnown,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Nearer => "nearer",
            Self::Further => "further",
            Self::NotKnown => "not_known",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearOfBoth {
    pub year: i32,
    pub days: usize,
    pub days_apart: usize,
    pub off_by: [Option<f64>; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Compared {
    pub days_left: usize,
    pub part: Part,
    pub strikes: Strikes,
    pub days: usize,
    pub days_apart: usize,
    pub miss_less_by: Option<f64>,
    pub range: Option<[f64; 2]>,
    pub against: Against,
    pub years: Vec<YearOfBoth>,
}

struct Both<'a> {
    date: Date,
    clocks: [&'a Sums; 2],
}

impl Both<'_> {
    fn is_apart(&self, rule: usize) -> bool {
        let [chosen, alike] = self.clocks;
        chosen.clock[rule] != alike.clock[rule]
    }

    fn squared_misses(&self, rule: usize) -> Option<[f64; 2]> {
        let worth = self.clocks[1].time_value;
        (worth > 0.0).then(|| self.clocks.map(|sums| (sums.errors[rule] / worth).powi(2)))
    }
}

pub fn compared(
    chosen: &[DecayOfDay],
    alike: &[DecayOfDay],
    rule: usize,
    redraws: usize,
) -> Vec<Compared> {
    let beside: BTreeMap<Date, &DecayOfDay> = alike.iter().map(|day| (day.date, day)).collect();
    let mut found = Vec::new();
    for days_left in NEAR {
        for part in Part::judged(days_left).iter().copied() {
            for strikes in Strikes::ALL {
                let near = chosen.iter().filter(|day| day.days_left == days_left);
                let both = near.filter_map(|day| {
                    let clocks =
                        [day, beside.get(&day.date)?].map(|day| day.parts.get(&(part, strikes)));
                    let [Some(chosen), Some(alike)] = clocks else {
                        return None;
                    };
                    Some(Both {
                        date: day.date,
                        clocks: [chosen, alike],
                    })
                });
                let both: Vec<Both<'_>> = both.collect();
                let apart = both.iter().filter(|day| day.is_apart(rule));
                let misses: Vec<[f64; 2]> =
                    apart.filter_map(|day| day.squared_misses(rule)).collect();
                let mut less = Vec::new();
                drawn(misses.len(), redraws, SEED ^ found.len() as u64, |counts| {
                    less.extend(miss_less_by(&misses, |at| f64::from(counts[at])));
                });
                let range = middle_90(less);
                found.push(Compared {
                    days_left,
                    part,
                    strikes,
                    days: both.len(),
                    days_apart: misses.len(),
                    miss_less_by: miss_less_by(&misses, |_| 1.0),
                    range,
                    against: Against::of(range),
                    years: by_year(&both, rule),
                });
            }
        }
    }
    found
}

fn miss_less_by(misses: &[[f64; 2]], count: impl Fn(usize) -> f64) -> Option<f64> {
    let [chosen, alike] = [0, 1].map(|clock| {
        let days = misses.iter().enumerate();
        days.map(|(at, day)| count(at) * day[clock]).sum::<f64>()
    });
    (alike > 0.0).then(|| 1.0 - chosen / alike)
}

fn by_year(both: &[Both<'_>], rule: usize) -> Vec<YearOfBoth> {
    let mut years: BTreeMap<i32, Vec<&Both<'_>>> = BTreeMap::new();
    for day in both {
        years.entry(day.date.year()).or_default().push(day);
    }
    let rows = years.into_iter().map(|(year, days)| YearOfBoth {
        year,
        days: days.len(),
        days_apart: days.iter().filter(|day| day.is_apart(rule)).count(),
        off_by: [0, 1].map(|clock| {
            let sums = days.iter().map(|day| day.clocks[clock]);
            let (errors, time) = sums.fold((0.0, 0.0), |(errors, time), sums| {
                (errors + sums.errors[rule], time + sums.clock[rule])
            });
            (time > 0.0).then(|| errors / time)
        }),
    });
    rows.collect()
}

pub fn clocks_json(chosen: &[DecayOfDay], alike: &[DecayOfDay], redraws: usize) -> Value {
    let rule = rule_used(&verdicts(chosen, |day| &day.parts, redraws));
    let parts = compared(chosen, alike, rule, redraws).into_iter();
    let parts = parts.map(|part| {
        let years = part.years.iter().map(|year| {
            json!({
                "year": year.year,
                "days": year.days,
                "days_apart": year.days_apart,
                "real_less_predicted_over_time": year.off_by,
            })
        });
        json!({
            "days_left": part.days_left,
            "part": part.part.name(),
            "strikes": part.strikes.name(),
            "days": part.days,
            "days_apart": part.days_apart,
            "miss_less_by": part.miss_less_by,
            "range": part.range,
            "against_every_day_alike": part.against.name(),
            "years": years.collect::<Vec<Value>>(),
        })
    });
    json!({
        "about": ABOUT,
        "rule": RULES[rule],
        "parts": parts.collect::<Vec<Value>>(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/two_clocks.rs"]
mod tests;

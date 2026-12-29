use crate::whatif::alike::weight;
use crate::whatif::judging::Start;
use crate::whatif::known::NotKnown;
use crate::whatif::paths::{Swap, swapped};
use crate::whatif::played::PlayedDay;
use crate::whatif::price::Pricer;
use crate::whatif::priced_seen::{BOTH, LEFT, MOST_DAYS_LEFT};
use crate::whatif::smiles::cut_at;
use crate::whatif::spot::MINUTE;
use crate::whatif::then::Then;
use crate::whatif::unread::unread_from;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub const ENDS: [&str; 2] = ["60_minutes", "last_smile"];
pub const PLACES: [(&str, f64); 3] = [
    ("two_places_below", -2.0),
    ("at_the_money", 0.0),
    ("two_places_above", 2.0),
];
pub const LENT: [&str; 3] = [
    "lent_as_a_ratio",
    "lent_as_a_difference",
    "lent_by_the_clock_of_its_own_day",
];
const HOUR: usize = 60;
const PERCENT: f64 = 100.0;
const SHARES: [f64; 5] = [0.05, 0.25, 0.5, 0.75, 0.95];
const MIDDLE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Among {
    pub real: f64,
    pub at: [f64; SHARES.len()],
}

impl Among {
    pub fn of(values: impl Iterator<Item = (f64, f64)>, real: f64) -> Option<Self> {
        let counts = |(value, weight): &(f64, f64)| value.is_finite() && *weight > 0.0;
        let mut values: Vec<(f64, f64)> = values.filter(counts).collect();
        if values.is_empty() || !real.is_finite() {
            return None;
        }
        values.sort_by(|a, b| a.0.total_cmp(&b.0));
        let whole: f64 = values.iter().map(|(_, weight)| weight).sum();
        let last = values[values.len() - 1].0;
        let at = SHARES.map(|share| {
            let mut so_far = 0.0;
            let reaches = values.iter().find(|(_, weight)| {
                so_far += weight;
                so_far >= share * whole
            });
            reaches.map_or(last, |(value, _)| *value)
        });
        Some(Self { real, at })
    }

    fn holds(&self, [low, high]: [usize; 2]) -> bool {
        (self.at[low]..=self.at[high]).contains(&self.real)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OfAYear {
    pub weight: f64,
    pub ratio: f64,
    pub by_its_own_clock: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtAnEnd {
    pub on_the_paths: [Option<Among>; PLACES.len()],
    pub lent: [Option<Among>; LENT.len()],
    pub years: BTreeMap<i32, OfAYear>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnPartSeen {
    pub date: Date,
    pub days_left: usize,
    pub ends: [Option<AtAnEnd>; ENDS.len()],
}

#[derive(Debug, Clone, Copy)]
struct Lender {
    year: i32,
    weight: f64,
    ratio: f64,
    difference: f64,
}

struct Asked<'a, D> {
    start: &'a Start<'a, D>,
    own_clocks: Vec<Option<Then>>,
}

impl<D: PlayedDay> Asked<'_, D> {
    fn lender(&self, then: &Then, until: usize) -> Option<Lender> {
        let (behind, from) = (self.start.behind, self.start.paths.from);
        let walk = behind.walk(then);
        let now = self.start.known.india_vix()? / PERCENT;
        let mut ratio = 0.0;
        let runs = behind.runs(from).into_iter();
        for run in runs.filter(|run| run.from < until) {
            let sized_at = if behind.form.remembers {
                run.from
            } else {
                from
            };
            let lent = behind.lent(then, run, sized_at, self.start.dialled)?;
            ratio += f64::from(lent.own[until.min(run.to) - run.from - 1]).ln();
        }
        let grew = then.height(until)? / then.height(from)?;
        Some(Lender {
            year: walk.date.year(),
            weight: weight(now, walk.vix(from)?),
            ratio,
            difference: grew * (1.0 - (-ratio).exp()),
        })
    }

    fn at_an_end(&self, minute: usize) -> Result<Option<AtAnEnd>, NotKnown> {
        let Start {
            known,
            behind,
            paths,
            dialled,
            ..
        } = *self.start;
        let around = (known, behind, dialled);
        let ruled = |index: Option<&[f32]>| {
            let swap = Swap {
                index,
                by_the_rule: true,
                ..Swap::default()
            };
            swapped(around, paths, swap)
        };
        let ends = known.second() + minute as u64 * MINUTE;
        let real = cut_at(self.start.day, self.start.read.timed(), ends);
        let way = self.start.way.column().path(0);
        let Some(real) = real.filter(|_| way.get(minute).is_some_and(|level| !level.is_nan()))
        else {
            return Ok(None);
        };
        let (alone, there) = (ruled(None)?, ruled(Some(&way))?);
        let price = |paths| Pricer::new(known, behind, paths, dialled);
        let (drawn, alone, there) = (price(paths)?, price(&alone)?, price(&there)?);
        let height = known.cut().height;
        let on_the_paths = PLACES.map(|(_, place)| {
            let x = place * height;
            let came = (real.at(x)? / there.at_place(x, 0, minute)).ln();
            let of = |path: usize| {
                let own = drawn.at_place(x, path, minute) / alone.at_place(x, path, minute);
                (own.ln(), 1.0)
            };
            Among::of((0..paths.count).map(of), came)
        });
        let ruled = there.at_place(0.0, 0, minute);
        let ratio = (real.height / ruled).ln();
        let until = paths.from + minute;
        let lenders: Vec<Option<Lender>> = {
            let days = behind.alike().iter();
            days.map(|then| self.lender(then, until)).collect()
        };
        let own_clocks: Vec<Option<Lender>> = {
            let days = self.own_clocks.iter();
            days.map(|then| self.lender(then.as_ref()?, until))
                .collect()
        };
        let among = |lenders: &[Option<Lender>], of: fn(&Lender) -> f64, real: f64| {
            let values = lenders.iter().flatten();
            Among::of(values.map(|lender| (of(lender), lender.weight)), real)
        };
        let mut years: BTreeMap<i32, OfAYear> = BTreeMap::new();
        for (lender, own) in lenders.iter().zip(&own_clocks) {
            let Some((lender, own)) = lender.as_ref().zip(own.as_ref()) else {
                continue;
            };
            let year = years.entry(lender.year).or_default();
            year.weight += lender.weight;
            year.ratio += lender.weight * lender.ratio;
            year.by_its_own_clock += lender.weight * own.ratio;
        }
        Ok(Some(AtAnEnd {
            on_the_paths,
            lent: [
                among(&lenders, |lender| lender.ratio, ratio),
                among(
                    &lenders,
                    |lender| lender.difference,
                    (real.height - ruled) / height,
                ),
                among(&own_clocks, |lender| lender.ratio, ratio),
            ],
            years,
        }))
    }
}

pub fn own_part_seen<D: PlayedDay>(start: &Start<'_, D>) -> Option<OwnPartSeen> {
    let day = start.known.day();
    if day.days_left > MOST_DAYS_LEFT {
        return None;
    }
    let read = start.read;
    let asked = Asked {
        start,
        own_clocks: start
            .behind
            .by_their_own_clocks(read.table(), &read.around()),
    };
    let open = start.known.hours().open;
    let last = unread_from(day.expiry, day.days_left, open).min(start.behind.close());
    let last = last - start.paths.from;
    let at = |minute: usize| match (1..=last).contains(&minute) {
        true => asked.at_an_end(minute).ok()?,
        false => None,
    };
    Some(OwnPartSeen {
        date: start.known.date(),
        days_left: day.days_left,
        ends: [at(HOUR), at(last)],
    })
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), value| (sum + value, count + 1.0));
    (count > 0.0).then(|| sum / count)
}

fn told(among: &[Among]) -> Value {
    let count = |holds: &dyn Fn(&Among) -> bool| among.iter().filter(|day| holds(day)).count();
    let at = |share: usize| mean(among.iter().map(|day| day.at[share]));
    json!({
        "days": among.len(),
        "real": mean(among.iter().map(|day| day.real)),
        "middle": at(MIDDLE),
        "middle_half": [at(MIDDLE - 1), at(MIDDLE + 1)],
        "middle_90": [at(0), at(SHARES.len() - 1)],
        "real_above_the_middle": count(&|day| day.real > day.at[MIDDLE]),
        "real_within_the_half": count(&|day| day.holds([MIDDLE - 1, MIDDLE + 1])),
        "real_within_90": count(&|day| day.holds([0, SHARES.len() - 1])),
    })
}

fn lenders_told(ends: &[&AtAnEnd]) -> Value {
    let years: BTreeSet<i32> = ends
        .iter()
        .flat_map(|end| end.years.keys())
        .copied()
        .collect();
    let each = years.into_iter().map(|year| {
        let held: Vec<&OfAYear> = ends.iter().filter_map(|end| end.years.get(&year)).collect();
        let of = |sum: fn(&OfAYear) -> f64| mean(held.iter().map(|held| sum(held) / held.weight));
        let share = ends.iter().map(|end| {
            let whole: f64 = end.years.values().map(|held| held.weight).sum();
            end.years.get(&year).map_or(0.0, |held| held.weight) / whole
        });
        let told = json!({
            "share_of_the_weight": mean(share.filter(|share| share.is_finite())),
            "ratio": of(|held| held.ratio),
            "by_the_clock_of_its_own_day": of(|held| held.by_its_own_clock),
        });
        (year.to_string(), told)
    });
    Value::Object(each.collect())
}

fn group_told(days: &[&OwnPartSeen]) -> Value {
    let ends = ENDS.iter().enumerate().map(|(end, name)| {
        let ends: Vec<&AtAnEnd> = days
            .iter()
            .filter_map(|day| day.ends[end].as_ref())
            .collect();
        let mut of = Map::new();
        for (place, (name, _)) in PLACES.iter().enumerate() {
            let held = ends.iter().filter_map(|end| end.on_the_paths[place]);
            of.insert(format!("paths_{name}"), told(&held.collect::<Vec<Among>>()));
        }
        for (lent, name) in LENT.iter().enumerate() {
            let held = ends.iter().filter_map(|end| end.lent[lent]);
            of.insert((*name).to_string(), told(&held.collect::<Vec<Among>>()));
        }
        of.insert("lenders_by_their_year".to_string(), lenders_told(&ends));
        ((*name).to_string(), Value::Object(of))
    });
    Value::Object(ends.collect())
}

pub fn own_part_json(seen: &[OwnPartSeen]) -> Value {
    let groups = [(BOTH, None), (LEFT[0], Some(0)), (LEFT[1], Some(1))];
    let groups = groups.map(|(group, left)| {
        let is_in = |day: &&OwnPartSeen| left.is_none_or(|left| day.days_left == left);
        let days: Vec<&OwnPartSeen> = seen.iter().filter(is_in).collect();
        let years: BTreeSet<i32> = days.iter().map(|day| day.date.year()).collect();
        let mut of = Map::new();
        of.insert("all_years".to_string(), group_told(&days));
        for year in years {
            let in_it = days.iter().filter(|day| day.date.year() == year);
            let in_it: Vec<&OwnPartSeen> = in_it.copied().collect();
            of.insert(year.to_string(), group_told(&in_it));
        }
        (group.to_string(), Value::Object(of))
    });
    json!({
        "judges": false,
        "counted_as": "the logarithm of real volatility over the rule's; a difference in the height at the start",
        "groups": groups.into_iter().collect::<Map<String, Value>>(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/own_part.rs"]
mod tests;

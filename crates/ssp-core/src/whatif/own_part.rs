use crate::whatif::alike::weight;
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{SMALL, Small};
use crate::whatif::judging::Start;
use crate::whatif::known::NotKnown;
use crate::whatif::own_part_pieces::{
    Pieces, SMALL_MOVES, SmallMoves, pieces, pieces_told, small_moves_told,
};
use crate::whatif::own_part_spells::{at_the_shares, spells_json};
use crate::whatif::paths::{Swap, swapped, today};
use crate::whatif::played::PlayedDay;
use crate::whatif::price::Pricer;
use crate::whatif::priced_seen::{BOTH, LEFT, MOST_DAYS_LEFT, WENT};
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
pub const LENT: [&str; 5] = [
    "lent_as_a_ratio",
    "lent_as_a_difference",
    "lent_by_the_clock_of_its_own_day",
    "lent_by_the_rule_of_its_own_year",
    "lent_by_both_of_its_own_time",
];
const TODAY: usize = 0;
const OWN_CLOCK: usize = 1;
const OWN_RULE: usize = 2;
const OWN_BOTH: usize = 3;
const HOUR: usize = 60;
const PERCENT: f64 = 100.0;
const SHARES: [f64; 5] = [0.05, 0.25, 0.5, 0.75, 0.95];
pub const MIDDLE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Among {
    pub real: f64,
    pub at: [f64; SHARES.len()],
    pub apart: f64,
}

impl Among {
    pub fn of(values: impl Iterator<Item = (f64, f64)>, real: f64) -> Option<Self> {
        let counts = |(value, weight): &(f64, f64)| value.is_finite() && *weight > 0.0;
        let values: Vec<(f64, f64)> = values.filter(counts).collect();
        if values.is_empty() || !real.is_finite() {
            return None;
        }
        let at = at_the_shares(values.clone(), SHARES);
        let apart = values.iter();
        let apart = apart.map(|(value, weight)| ((value - at[MIDDLE]).abs(), *weight));
        let [apart] = at_the_shares(apart.collect(), [SHARES[MIDDLE]]);
        Some(Self { real, at, apart })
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
    pub ruled: f64,
    pub by_its_own_rule: f64,
    pub by_both: f64,
    pub small: Small,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtAnEnd {
    pub went: f64,
    pub on_the_paths: [Option<Among>; PLACES.len()],
    pub pieces: Pieces,
    pub small: [Option<Among>; SMALL],
    pub lent: [Option<Among>; LENT.len()],
    pub years: BTreeMap<i32, OfAYear>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnPartSeen {
    pub date: Date,
    pub days_left: usize,
    pub lively: f64,
    pub ends: [Option<AtAnEnd>; ENDS.len()],
}

#[derive(Debug, Clone, Copy)]
struct Lender {
    year: i32,
    weight: f64,
    ratio: f64,
    difference: f64,
    small: Small,
}

struct Asked<'a, D, F> {
    start: &'a Start<'a, D>,
    own_clocks: Vec<Option<Then>>,
    small: SmallMoves,
    rule_of: F,
}

impl<D: PlayedDay, R: Dialled, F: Fn(Date) -> Option<R>> Asked<'_, D, F> {
    fn lender(&self, then: &Then, until: usize, dialled: &dyn Dialled) -> Option<Lender> {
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
            let lent = behind.lent(then, run, sized_at, dialled)?;
            ratio += f64::from(lent.own[until.min(run.to) - run.from - 1]).ln();
        }
        let grew = then.height(until)? / then.height(from)?;
        Some(Lender {
            year: walk.date.year(),
            weight: weight(now, walk.vix(from)?),
            ratio,
            difference: grew * (1.0 - (-ratio).exp()),
            small: self.small.of_a_lender(behind, then, until),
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
        let own_at = |place: f64| {
            let x = place * height;
            let at =
                |of: &Pricer<'_>, path: usize| of.at_place(x, &of.path_at(path, minute), minute);
            let came = (real.at(x)? / at(&there, 0)).ln();
            let own = |path: usize| ((at(&drawn, path) / at(&alone, path)).ln(), 1.0);
            Among::of((0..paths.count).map(own), came)
        };
        let ruled = there.at_place(0.0, &there.path_at(0, minute), minute);
        let ratio = (real.height / ruled).ln();
        let until = paths.from + minute;
        let told = behind
            .alike()
            .iter()
            .zip(&self.own_clocks)
            .map(|(then, own)| {
                let rule = (self.rule_of)(behind.walk(then).date);
                let rule = rule.as_ref().map(|rule| rule as &dyn Dialled);
                let by = |then: Option<&Then>, dialled: Option<&dyn Dialled>| {
                    self.lender(then?, until, dialled?)
                };
                [
                    by(Some(then), Some(dialled)),
                    by(own.as_ref(), Some(dialled)),
                    by(Some(then), rule),
                    by(own.as_ref(), rule),
                ]
            });
        let told: Vec<[Option<Lender>; 4]> = told.collect();
        let among = |told_by: usize, of: fn(&Lender) -> f64, real: f64| {
            let values = told.iter().filter_map(|lender| lender[told_by].as_ref());
            Among::of(values.map(|lender| (of(lender), lender.weight)), real)
        };
        let mut years: BTreeMap<i32, OfAYear> = BTreeMap::new();
        for [lender, own, by_rule, by_both] in &told {
            let Some((lender, own)) = lender.as_ref().zip(own.as_ref()) else {
                continue;
            };
            let year = years.entry(lender.year).or_default();
            year.weight += lender.weight;
            year.ratio += lender.weight * lender.ratio;
            year.by_its_own_clock += lender.weight * own.ratio;
            for (sum, moved) in year.small.iter_mut().zip(lender.small) {
                *sum += lender.weight * moved.abs();
            }
            if let Some((by_rule, by_both)) = by_rule.as_ref().zip(by_both.as_ref()) {
                year.ruled += lender.weight;
                year.by_its_own_rule += lender.weight * by_rule.ratio;
                year.by_both += lender.weight * by_both.ratio;
            }
        }
        Ok(Some(AtAnEnd {
            went: f64::from(way[minute]) - f64::from(way[0]),
            on_the_paths: PLACES.map(|(_, place)| own_at(place)),
            pieces: pieces(
                [&drawn, &alone, &there],
                (minute, paths.count),
                height,
                |x| real.at(x),
            ),
            small: self.small.beside(self.start, minute),
            lent: [
                among(TODAY, |lender| lender.ratio, ratio),
                among(
                    TODAY,
                    |lender| lender.difference,
                    (real.height - ruled) / height,
                ),
                among(OWN_CLOCK, |lender| lender.ratio, ratio),
                among(OWN_RULE, |lender| lender.ratio, ratio),
                among(OWN_BOTH, |lender| lender.ratio, ratio),
            ],
            years,
        }))
    }
}

pub fn own_part_seen<D: PlayedDay, R: Dialled>(
    start: &Start<'_, D>,
    rule_of: impl Fn(Date) -> Option<R>,
) -> Option<OwnPartSeen> {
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
        small: SmallMoves::of(start)?,
        rule_of,
    };
    let open = start.known.hours().open;
    let last = unread_from(day.expiry, day.days_left, open).min(start.behind.close());
    let last = last - start.paths.from;
    let at = |minute: usize| match (1..=last).contains(&minute) {
        true => asked.at_an_end(minute).ok()?,
        false => None,
    };
    let vix = start.known.india_vix()? / PERCENT;
    let so_far = today(start.known);
    Some(OwnPartSeen {
        date: start.known.date(),
        days_left: day.days_left,
        lively: start.behind.size(so_far.logs(), so_far.last(), vix) / vix,
        ends: [at(HOUR), at(last)],
    })
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), value| (sum + value, count + 1.0));
    (count > 0.0).then(|| sum / count)
}

pub fn told(among: &[Among]) -> Value {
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

fn share_with_a_rule(years: &BTreeMap<i32, OfAYear>) -> f64 {
    let sum = |of: fn(&OfAYear) -> f64| years.values().map(of).sum::<f64>();
    sum(|held| held.ruled) / sum(|held| held.weight)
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
        let ruled = |sum: fn(&OfAYear) -> f64| {
            let held = held.iter().filter(|held| held.ruled > 0.0);
            mean(held.map(|held| sum(held) / held.ruled))
        };
        let told = json!({
            "share_of_the_weight": mean(share.filter(|share| share.is_finite())),
            "ratio": of(|held| held.ratio),
            "by_the_clock_of_its_own_day": of(|held| held.by_its_own_clock),
            "by_the_rule_of_its_own_year": ruled(|held| held.by_its_own_rule),
            "by_both_of_its_own_time": ruled(|held| held.by_both),
            "how_far_its_small_moves_go": SMALL_MOVES.iter().enumerate().map(|(of, name)| {
                let far = held.iter().map(|held| held.small[of] / held.weight);
                ((*name).to_string(), json!(mean(far.filter(|far| far.is_finite()))))
            }).collect::<Map<String, Value>>(),
        });
        (year.to_string(), told)
    });
    Value::Object(each.collect())
}

fn group_told(days: &[&OwnPartSeen], went: impl Fn(f64) -> bool) -> Value {
    let ends = ENDS.iter().enumerate().map(|(end, name)| {
        let ends: Vec<&AtAnEnd> = days
            .iter()
            .filter_map(|day| day.ends[end].as_ref())
            .filter(|end| went(end.went))
            .collect();
        let mut of = Map::new();
        for (place, (name, _)) in PLACES.iter().enumerate() {
            let held = ends.iter().filter_map(|end| end.on_the_paths[place]);
            of.insert(format!("paths_{name}"), told(&held.collect::<Vec<Among>>()));
        }
        of.extend(pieces_told(&ends));
        of.insert("small_moves".to_string(), small_moves_told(&ends));
        for (lent, name) in LENT.iter().enumerate() {
            let held = ends.iter().filter_map(|end| end.lent[lent]);
            of.insert((*name).to_string(), told(&held.collect::<Vec<Among>>()));
        }
        let share = ends.iter().map(|end| share_with_a_rule(&end.years));
        let share = json!(mean(share.filter(|share| share.is_finite())));
        of.insert("share_with_a_rule_of_its_own_year".to_string(), share);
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
        of.insert("all_years".to_string(), group_told(&days, |_| true));
        for (went, name) in WENT.iter().enumerate() {
            let is_it = |moved: f64| [moved < 0.0, moved > 0.0][went];
            of.insert((*name).to_string(), group_told(&days, is_it));
        }
        for year in years {
            let in_it = days.iter().filter(|day| day.date.year() == year);
            let in_it: Vec<&OwnPartSeen> = in_it.copied().collect();
            of.insert(year.to_string(), group_told(&in_it, |_| true));
        }
        (group.to_string(), Value::Object(of))
    });
    json!({
        "judges": false,
        "counted_as": "the logarithm of real volatility over the rule's; a difference in the height at the start",
        "groups": groups.into_iter().collect::<Map<String, Value>>(),
        "by_how_lively_the_day_is_expected_to_be": spells_json(seen),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/own_part.rs"]
mod tests;

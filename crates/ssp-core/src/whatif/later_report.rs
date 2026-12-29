use crate::whatif::days::TradingDays;
use crate::whatif::dials_report::dials;
use crate::whatif::errors::{DayErrors, Distance, Hour};
use crate::whatif::form::{After, Form, Group, Key, Way};
use crate::whatif::grown::{Grown, gains};
use crate::whatif::growth::PLACES;
use crate::whatif::later::{
    Bending, ITS_OWN, Later, LaterDay, Place, SHARED, Sums, TOLD, over_the_night,
};
use crate::whatif::limits::Limits;
use crate::whatif::make::YearRule;
use crate::whatif::nights::Morning;
use crate::whatif::redraw::{SEED, drawn, middle_90, share_above_zero};
use crate::whatif::report::{errors, marked};
use crate::whatif::right_rule::{Told, marks_told};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const TOGETHER: &str = "2_or_more";
const NAMES: [&str; TOLD] = ["m", "k", "shared", "its_own"];
const RULES: [&str; 2] = ["shared", "its_own"];
const LESS: [(&str, usize, usize); 1] = [("its_own_than_the_shared", SHARED, ITS_OWN)];
const FAIR_TO_JUDGE_ALONE: f64 = 0.95;
const TIMES_AS_MANY: usize = 10;
const OUTSIDE_A_SIDE: usize = 2_000;
const LEAST_DAYS: usize = 40;
const ONE_DAY_LEFT: &str = "1";

type Its = BTreeMap<Later, Vec<YearRule>>;

pub struct Found<'a> {
    pub form: Form,
    pub its_own: &'a Its,
    pub days: &'a [LaterDay],
    pub bending: &'a [Bending],
    pub trading: &'a TradingDays,
}

fn of_day(day: &LaterDay, wanted: impl Fn(&Place) -> bool) -> Option<Sums> {
    let mut sums = Sums::default();
    let held = day.cells.iter().filter(|(place, _)| wanted(place));
    held.for_each(|(_, held)| sums.add(held));
    (sums.options > 0).then_some(sums)
}

fn is_far(distance: Distance) -> bool {
    distance == Distance::Far
}

fn missed(days: &[&LaterDay], redraws: usize) -> Vec<Value> {
    let mut rows = Vec::new();
    for after in After::ALL {
        for (side, way) in [
            ("both", None),
            ("fall", Some(Way::Fall)),
            ("rise", Some(Way::Rise)),
        ] {
            for (away, far) in [
                ("all", None),
                ("below_1_percent", Some(false)),
                ("1_to_3_percent", Some(true)),
            ] {
                let wanted = |place: &Place| {
                    let sided = way.is_none_or(|way| place.way == way);
                    let away = far.is_none_or(|far| is_far(place.distance) == far);
                    place.after == after && sided && away
                };
                let held: Vec<Sums> = days.iter().filter_map(|day| of_day(day, wanted)).collect();
                if held.is_empty() {
                    continue;
                }
                let mean = |of: &dyn Fn(&Sums) -> f64| {
                    let each = held.iter().map(|day| of(day) / f64::from(day.options));
                    each.sum::<f64>() / held.len() as f64
                };
                let time_value = mean(&|day| day.time_value);
                let rupees: [f64; TOLD] = std::array::from_fn(|rule| mean(&|day| day.missed[rule]));
                let less = |(name, old, new): (&str, usize, usize)| {
                    let gains = held
                        .iter()
                        .map(|day| (day.missed[old] - day.missed[new]) / f64::from(day.options));
                    let seed = SEED ^ rows.len() as u64;
                    let gains: Vec<f64> = gains.collect();
                    let told = json!({
                        "by": 1.0 - rupees[new] / rupees[old],
                        "in_redraws": share_above_zero(&gains, redraws, seed),
                    });
                    (name.to_string(), told)
                };
                let less: Map<String, Value> = LESS.into_iter().map(less).collect();
                let named = |of: &dyn Fn(f64) -> f64| -> Map<String, Value> {
                    let each = NAMES.iter().zip(rupees);
                    each.map(|(name, rupees)| (name.to_string(), json!(of(rupees))))
                        .collect()
                };
                rows.push(json!({
                    "after": after.name(),
                    "side": side,
                    "distance": away,
                    "days": held.len(),
                    "options": held.iter().map(|day| u64::from(day.options)).sum::<u64>(),
                    "time_value": time_value,
                    "missed": named(&|rupees| rupees),
                    "missed_of_the_time_value": named(&|rupees| rupees / time_value),
                    "misses_less": less,
                }));
            }
        }
    }
    rows
}

#[derive(Debug, Clone, Copy)]
struct Cell {
    after: After,
    way: Way,
    is_a_put: bool,
    distance: Option<Distance>,
    hour: Option<Hour>,
}

impl Cell {
    fn all() -> Vec<Self> {
        let mut cells = Vec::new();
        let distances = Distance::JUDGED.map(|distance| (Some(distance), None));
        let hours = Hour::ALL.map(|hour| (None, Some(hour)));
        for (after, parts) in [
            (After::Sixty, distances),
            (After::Close, distances),
            (After::Sixty, hours),
        ] {
            for way in Way::ALL {
                for is_a_put in [true, false] {
                    cells.extend(parts.map(|(distance, hour)| Self {
                        after,
                        way,
                        is_a_put,
                        distance,
                        hour,
                    }));
                }
            }
        }
        cells
    }

    fn holds(&self, place: &Place) -> bool {
        let its = (place.after, place.way, place.is_a_put) == (self.after, self.way, self.is_a_put);
        its && self.distance.is_none_or(|held| place.distance == held)
            && self.hour.is_none_or(|held| place.hour == held)
    }

    fn name(&self) -> String {
        let options = if self.is_a_put { "puts" } else { "calls" };
        let of = self.distance.map(Distance::name);
        let of = of.or(self.hour.map(Hour::name)).unwrap_or("all");
        let after = self.after.name();
        format!("{options} {of} after a {} at {after}", self.way.name())
    }
}

fn one_way(days: &[&LaterDay], redraws: usize) -> Value {
    let cells = Cell::all();
    let of = |(cell, day): (&Cell, &&LaterDay)| {
        of_day(day, |place| cell.holds(place)).map_or([0.0; 3], |sums| {
            let options = f64::from(sums.options);
            [sums.time_value, sums.signed[SHARED], sums.signed[ITS_OWN]].map(|sum| sum / options)
        })
    };
    let held: Vec<Vec<[f64; 3]>> = cells
        .iter()
        .map(|cell| days.iter().map(|day| of((cell, day))).collect())
        .collect();
    let mut again = vec![[Vec::new(), Vec::new()]; cells.len()];
    drawn(days.len(), redraws * TIMES_AS_MANY, SEED, |counts| {
        for (held, again) in held.iter().zip(&mut again) {
            let mut sums = [0.0; 3];
            for (day, count) in held.iter().zip(counts).filter(|(_, count)| **count > 0) {
                for (sum, value) in sums.iter_mut().zip(day) {
                    *sum += f64::from(*count) * value;
                }
            }
            if sums[0] > 0.0 {
                again[0].push(sums[1] / sums[0]);
                again[1].push(sums[2] / sums[0]);
            }
        }
    });
    let mut outside = [Vec::new(), Vec::new()];
    let mut rows = Vec::new();
    for ((cell, held), again) in cells.iter().zip(&held).zip(again) {
        let read = held
            .iter()
            .filter(|day| day[0] != 0.0 || day[1] != 0.0)
            .count();
        let sum = |part: usize| held.iter().map(|day| day[part]).sum::<f64>();
        let mut row = json!({"cell": cell.name(), "days": read});
        for (rule, mut found) in again.into_iter().enumerate() {
            found.sort_by(f64::total_cmp);
            let cut = found.len() / OUTSIDE_A_SIDE;
            let ends = found
                .get(cut)
                .zip(found.len().checked_sub(cut + 1).map(|at| &found[at]));
            let is_outside = ends.is_some_and(|(low, high)| *low > 0.0 || *high < 0.0);
            let is_outside = is_outside && read >= LEAST_DAYS;
            if is_outside {
                outside[rule].push(cell.name());
            }
            row[RULES[rule]] = json!({
                "missed_of_the_time_value": sum(rule + 1) / sum(0),
                "rupees": sum(rule + 1) / read as f64,
                "999_of_1000": ends.map(|(low, high)| [*low, *high]),
                "outside_luck": is_outside,
            });
        }
        rows.push(row);
    }
    let [shared, its_own] = outside;
    json!({
        "cells": rows,
        "outside_luck": {"shared": shared, "its_own": its_own},
    })
}

fn told(told: &Told) -> Value {
    let mut held = marked(&told.marks);
    held["a_right_rule_holds_them_in"] = json!(told.a_right_rule_holds_them);
    held
}

fn gained(days: &[&Grown], redraws: usize) -> Value {
    let found = gains(days.iter().map(|day| (1.0, *day)));
    let mut again: Vec<Vec<f64>> = vec![Vec::new(); PLACES.len()];
    drawn(days.len(), redraws, SEED, |counts| {
        let days = days.iter().zip(counts);
        let found = gains(days.map(|(day, count)| (f64::from(*count), *day)));
        for (again, found) in again.iter_mut().zip(found) {
            again.extend(found);
        }
    });
    json!({
        "days": days.len(),
        "gains": found,
        "ranges": again.into_iter().map(middle_90).collect::<Vec<_>>(),
    })
}

fn bends(found: &Found<'_>, redraws: usize) -> Value {
    let mornings: Vec<Morning> = found
        .bending
        .iter()
        .filter_map(|day| day.morning.clone())
        .collect();
    let name = |days_left: usize| match days_left {
        0 => None,
        1 => Some(ONE_DAY_LEFT),
        _ => Later::of(days_left).map(Later::name),
    };
    let mut rows = Vec::new();
    for asked in [ONE_DAY_LEFT]
        .into_iter()
        .chain(Later::ALL.map(Later::name))
    {
        let days = found.bending.iter();
        let days: Vec<&Bending> = days
            .filter(|day| name(day.days_left) == Some(asked))
            .collect();
        let by_day: Vec<&Grown> = days.iter().map(|day| &day.by_day).collect();
        let nights = days.iter().filter_map(|day| {
            let evening = day.evening.as_ref()?;
            over_the_night(evening, evening.next(&mornings, found.trading)?)
        });
        let nights: Vec<_> = nights.collect();
        let grown: Vec<&Grown> = nights.iter().map(|night| &night.grown).collect();
        let bends: Vec<[f64; 2]> = nights.iter().filter_map(|night| night.bends).collect();
        let mean = |of: &dyn Fn(&[f64; 2]) -> f64| {
            (!bends.is_empty()).then(|| bends.iter().map(of).sum::<f64>() / bends.len() as f64)
        };
        let gone = nights.iter().map(|night| night.gone).sum::<f64>() / nights.len() as f64;
        let mut over = gained(&grown, redraws);
        over["log_of_the_time_gone"] = json!(gone);
        over["one_move_away"] = json!({
            "nights": bends.len(),
            "evening": mean(&|bends| bends[0]),
            "morning": mean(&|bends| bends[1]),
        });
        rows.push(json!({
            "days_left": asked,
            "by_day": gained(&by_day, redraws),
            "over_the_night": over,
        }));
    }
    json!({"places": PLACES, "each": rows})
}

fn lacking(form: Form, made: &[YearRule], days: &[&LaterDay]) -> Vec<Value> {
    let years: BTreeSet<i32> = days.iter().map(|day| day.errors.date.year()).collect();
    let keys = || Key::all().filter(|key| key.group == Group::More);
    let of = |year: i32| {
        let rule = made.iter().find(|rule| rule.year == year);
        let held = move |key: &Key| rule.is_some_and(|rule| rule.at(form, *key).is_some());
        let lacks = keys().filter(move |key| !held(key));
        lacks
            .map(move |key| json!({"year": year, "after": key.after.name(), "way": key.way.name()}))
    };
    years.into_iter().flat_map(of).collect()
}

pub fn later_json(found: &Found<'_>, limits: &Limits, redraws: usize) -> Value {
    let mut groups = Map::new();
    let mut alone = true;
    let mut right = Map::new();
    let each = Later::ALL.map(|group| (group.name(), Some(group)));
    for (at, (name, group)) in each.into_iter().chain([(TOGETHER, None)]).enumerate() {
        let is_its = |day: &&LaterDay| {
            group.is_none_or(|group| Later::of(day.errors.days_left) == Some(group))
        };
        let days: Vec<&LaterDay> = found.days.iter().filter(is_its).collect();
        let judged: Vec<DayErrors> = days.iter().map(|day| day.errors.clone()).collect();
        let [shared, its_own] =
            [SHARED, ITS_OWN].map(|rule| marks_told(&judged, rule, limits, (redraws, at as u64)));
        let share = shared.a_right_rule_holds_them;
        alone &= group.is_none() || share.is_some_and(|share| share >= FAIR_TO_JUDGE_ALONE);
        right.insert(name.to_string(), json!(share));
        let mut numbers = group.map_or_else(Vec::new, |group| dials(&found.its_own[&group]));
        numbers.retain(|row| row["form"] == found.form.name() && row["group"] == TOGETHER);
        let lacks = group.map(|group| lacking(found.form, &found.its_own[&group], &days));
        groups.insert(
            name.to_string(),
            json!({
                "days": days.len(),
                "its_own_numbers": numbers,
                "shared_for_want_of_days": lacks,
                "missed": missed(&days, redraws),
                "marks_as_they_would_read": {"shared": told(&shared), "its_own": told(&its_own)},
                "missed_in_one_direction": one_way(&days, redraws),
            }),
        );
    }
    let every: Vec<DayErrors> = found.days.iter().map(|day| day.errors.clone()).collect();
    let mut control = errors(&every, &RULES, &[]);
    control.retain(|row| row["by"] == "group");
    json!({
        "judges": false,
        "a_right_rule_holds_the_marks_in": right,
        "to_be_judged": if alone { "each_group_by_itself" } else { "2_or_more_together" },
        "groups": groups,
        "errors_as_the_rule_s_own_report_has_them": control,
        "the_bend": bends(found, redraws),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/later_report.rs"]
mod tests;

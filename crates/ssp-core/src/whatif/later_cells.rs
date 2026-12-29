use crate::whatif::errors::{Distance, Hour, SIMPLE};
use crate::whatif::form::{After, Way};
use crate::whatif::hour_before::HourBefore;
use crate::whatif::later::{LaterDay, Place};
use crate::whatif::later_report::{RULES, of_day};
use crate::whatif::redraw::{SEED, drawn};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use time::Date;

const PARTS: usize = 1 + RULES.len();
const TIMES_AS_MANY: usize = 10;
const OUTSIDE_A_SIDE: usize = 2_000;
const LEAST_DAYS: usize = 40;

#[derive(Debug, Clone, Copy, Default)]
struct Cell {
    year: Option<i32>,
    after: Option<After>,
    way: Option<Way>,
    is_a_put: Option<bool>,
    distance: Option<Distance>,
    hour: Option<Hour>,
    before: Option<HourBefore>,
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
                        after: Some(after),
                        way: Some(way),
                        is_a_put: Some(is_a_put),
                        distance,
                        hour,
                        ..Self::default()
                    }));
                }
            }
        }
        cells
    }

    fn of_the_years(years: &BTreeSet<i32>) -> Vec<Self> {
        let mut cells = Vec::new();
        for year in years {
            for after in [After::Sixty, After::Long] {
                for hour in Hour::ALL {
                    cells.extend([true, false].map(|is_a_put| Self {
                        year: Some(*year),
                        after: Some(after),
                        is_a_put: Some(is_a_put),
                        hour: Some(hour),
                        ..Self::default()
                    }));
                }
            }
        }
        cells
    }

    fn of_the_hour_before() -> Vec<Self> {
        let mut cells = Vec::new();
        for after in [After::Sixty, After::Long] {
            for way in Way::ALL {
                cells.extend(HourBefore::ALL.map(|before| Self {
                    after: Some(after),
                    way: Some(way),
                    before: Some(before),
                    ..Self::default()
                }));
            }
        }
        cells
    }

    fn holds(&self, date: Date, place: &Place) -> bool {
        self.year.is_none_or(|held| date.year() == held)
            && self.after.is_none_or(|held| place.after == held)
            && self.is_a_put.is_none_or(|held| place.is_a_put == held)
            && self.before.is_none_or(|held| place.before == Some(held))
            && self.way.is_none_or(|held| place.way == held)
            && self.distance.is_none_or(|held| place.distance == held)
            && self.hour.is_none_or(|held| place.hour == held)
    }

    fn name(&self) -> String {
        let options = match self.is_a_put {
            None => "options",
            Some(true) => "puts",
            Some(false) => "calls",
        };
        let of = self.distance.map(Distance::name);
        let of = of.or(self.hour.map(Hour::name));
        let of = of.or(self.before.map(HourBefore::name)).unwrap_or("all");
        let way = self.way.map(|way| format!(" after a {}", way.name()));
        let year = self.year.map(|year| format!(" in {year}"));
        let [way, year] = [way, year].map(Option::unwrap_or_default);
        let after = self.after.map_or("all", After::name);
        format!("{options} {of}{way}{year} at {after}")
    }
}

pub(super) fn year_by_year(days: &[&LaterDay], redraws: usize) -> Value {
    let years = days.iter().map(|day| day.errors.date.year()).collect();
    read(&Cell::of_the_years(&years), days, (&RULES[..1], redraws))
}

pub(super) fn by_the_hour_before(days: &[&LaterDay], rules: usize, redraws: usize) -> Value {
    read(
        &Cell::of_the_hour_before(),
        days,
        (&RULES[..rules], redraws),
    )
}

pub(super) fn one_way(days: &[&LaterDay], rules: usize, redraws: usize) -> Value {
    read(&Cell::all(), days, (&RULES[..rules], redraws))
}

fn read(cells: &[Cell], days: &[&LaterDay], (rules, redraws): (&[&str], usize)) -> Value {
    let of = |(cell, day): (&Cell, &&LaterDay)| {
        of_day(day, |place| cell.holds(day.errors.date, place)).map_or([0.0; PARTS], |sums| {
            let part = |part: usize| match part.checked_sub(1) {
                None => sums.time_value,
                Some(rule) => sums.signed[SIMPLE + rule],
            };
            std::array::from_fn(|at| part(at) / f64::from(sums.options))
        })
    };
    let held: Vec<Vec<[f64; PARTS]>> = cells
        .iter()
        .map(|cell| days.iter().map(|day| of((cell, day))).collect())
        .collect();
    let mut again = vec![[const { Vec::new() }; RULES.len()]; cells.len()];
    drawn(days.len(), redraws * TIMES_AS_MANY, SEED, |counts| {
        for (held, again) in held.iter().zip(&mut again) {
            let mut sums = [0.0; PARTS];
            for (day, count) in held.iter().zip(counts).filter(|(_, count)| **count > 0) {
                for (sum, value) in sums.iter_mut().zip(day) {
                    *sum += f64::from(*count) * value;
                }
            }
            if sums[0] > 0.0 {
                for (again, sum) in again.iter_mut().zip(&sums[1..]) {
                    again.push(sum / sums[0]);
                }
            }
        }
    });
    let mut outside = [const { Vec::new() }; RULES.len()];
    let mut rows = Vec::new();
    for ((cell, held), again) in cells.iter().zip(&held).zip(again) {
        let read = held
            .iter()
            .filter(|day| day[0] != 0.0 || day[1] != 0.0)
            .count();
        let sum = |part: usize| held.iter().map(|day| day[part]).sum::<f64>();
        let mut row = json!({"cell": cell.name(), "days": read});
        for (rule, mut found) in again.into_iter().enumerate().take(rules.len()) {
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
            row[rules[rule]] = json!({
                "missed_of_the_time_value": sum(rule + 1) / sum(0),
                "rupees": sum(rule + 1) / read as f64,
                "999_of_1000": ends.map(|(low, high)| [*low, *high]),
                "outside_luck": is_outside,
            });
        }
        rows.push(row);
    }
    let outside = rules.iter().zip(outside);
    let outside = outside.map(|(rule, cells)| (rule.to_string(), json!(cells)));
    json!({
        "cells": rows,
        "outside_luck": outside.collect::<Map<String, Value>>(),
    })
}

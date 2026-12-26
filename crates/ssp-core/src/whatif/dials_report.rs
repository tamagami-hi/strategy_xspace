use crate::whatif::form::{Form, Key};
use crate::whatif::make::YearRule;
use crate::whatif::memory::Memory;
use crate::whatif::versions::{FormsMemory, Gained, Remembering, SHOWN, Shown};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub const ABOUT_DRIFTS_AT_THE_EDGE: &str = "a drift that came out at an end of its search, some 15% \
    an hour in the plan's: the search is not widened for it, since a real drift that large says \
    that something else is wrong; its rows have drift_inside false, and so inside";

const ABOUT_THE_MEMORY: &str = "each year takes the memory whose sum of daily errors was least over \
    the tested days before it; the rows under shown judge nothing: one dial made with each memory, \
    anew at the start of each year and at the start of each month";

pub fn dials(years: &[YearRule]) -> Vec<Value> {
    let mut held = Vec::new();
    for rule in years {
        for form in Form::all() {
            for key in Key::all() {
                if let Some(made) = rule.at(form, key) {
                    held.push(json!({
                        "year": rule.year,
                        "form": form.name(),
                        "after": key.after.name(),
                        "group": key.group.name(),
                        "way": key.way.name(),
                        "time": made.time.alone().time,
                        "time_range": made.time.time_range,
                        "drift": made.time.alone().drift,
                        "drift_range": made.time.drift_range,
                        "drift_inside": made.time.drift_inside,
                        "drift_points_an_hour": made.time.points_an_hour,
                        "dial": made.dial,
                        "ranges": made.ranges,
                        "days": made.days,
                        "from": made.from.name(),
                        "inside": made.all_inside(),
                    }));
                }
            }
        }
    }
    held
}

pub fn drifts_at_the_edge(years: &[YearRule]) -> Vec<Value> {
    let mut listed = BTreeSet::new();
    let mut held = Vec::new();
    for rule in years {
        for key in Key::all() {
            let made = Form::all().filter_map(|form| rule.at(form, key));
            for made in made.filter(|made| !made.time.drift_inside) {
                if listed.insert((rule.year, key.after, made.from)) {
                    held.push(json!({
                        "year": rule.year,
                        "after": key.after.name(),
                        "group": made.from.name(),
                        "drift": made.time.alone().drift,
                        "days": made.time.days,
                    }));
                }
            }
        }
    }
    held
}

pub fn remembering(found: &Remembering) -> Value {
    json!({
        "about": ABOUT_THE_MEMORY,
        "each_year": found.memories.iter().map(chosen).collect::<Vec<Value>>(),
        "against_every_day_alike": found.gained.iter().map(gained).collect::<Vec<Value>>(),
        "shown_for": SHOWN.name(),
        "shown": found.shown.iter().map(shown).collect::<Vec<Value>>(),
    })
}

fn by_memory(values: impl Iterator<Item = f64>) -> Map<String, Value> {
    let named = Memory::TRIED.into_iter().zip(values);
    named
        .map(|(memory, value)| (memory.name(), json!(value)))
        .collect()
}

fn chosen(held: &FormsMemory) -> Value {
    json!({
        "year": held.year,
        "form": held.form.name(),
        "memory": held.memory.name(),
        "days_scored": held.days_scored,
        "sums_of_daily_errors": by_memory(held.sums.iter().map(|(_, sum)| *sum)),
    })
}

fn gained(held: &Gained) -> Value {
    json!({
        "year": held.year,
        "days": held.days,
        "every_day_alike": held.alike,
        "each_year_s_memory": held.remembered,
        "better_in_redraws": held.better_in_redraws,
    })
}

fn shown(row: &Shown) -> Value {
    let [m, k] = row.simple;
    json!({
        "year": row.year,
        "after": row.key.after.name(),
        "group": row.key.group.name(),
        "way": row.key.way.name(),
        "days": row.days,
        "m": m,
        "k": k,
        "made_each_year": by_memory(row.by_the_year.into_iter()),
        "made_each_month": by_memory(row.by_the_month.into_iter()),
    })
}

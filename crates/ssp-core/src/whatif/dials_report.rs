use crate::whatif::form::{Form, Key};
use crate::whatif::make::YearRule;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const ABOUT_DRIFTS_AT_THE_EDGE: &str = "a drift that came out at an end of its search, some 15% \
    an hour in the plan's: the search is not widened for it, since a real drift that large says \
    that something else is wrong; its rows have drift_inside false, and so inside";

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

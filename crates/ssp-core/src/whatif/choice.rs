use crate::whatif::behind::Form;
use crate::whatif::judging::form_name;
use crate::whatif::mark::Mark;
use crate::whatif::ranges::{ALL_DAYS, LEFT, marks};
use crate::whatif::seen::{ENDS, Seen};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use time::Date;

pub const CHOSEN_ON: RangeInclusive<i32> = 2020..=2022;
const JUDGING_ENDS: [usize; 2] = [1, 2];

#[derive(Debug, Clone, PartialEq)]
pub struct Tried {
    pub form: Form,
    pub misses: [f64; JUDGING_ENDS.len()],
    pub marks: Vec<Mark>,
    pub edges_hold: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearOf {
    pub year: i32,
    pub by_days_left: [usize; LEFT.len()],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub days: usize,
    pub rests_on: Vec<YearOf>,
    pub tried: Vec<Tried>,
    pub chosen: Option<Form>,
}

fn whole(seen: &Seen) -> bool {
    JUDGING_ENDS.iter().all(|end| seen.ends[*end].is_some())
}

fn is_an_edge(mark: &Mark) -> bool {
    let judged = JUDGING_ENDS
        .iter()
        .any(|end| mark.what.ends_with(ENDS[*end].0));
    mark.mark == "B3" && mark.group == ALL_DAYS && judged
}

fn rests_on(seen: &[Seen]) -> Vec<YearOf> {
    let year = |year: i32| {
        let mut by_days_left = [0; LEFT.len()];
        for day in seen.iter().filter(|day| day.date.year() == year) {
            by_days_left[day.days_left.min(LEFT.len() - 1)] += 1;
        }
        YearOf { year, by_days_left }
    };
    CHOSEN_ON.map(year).collect()
}

pub fn choose(tried: Vec<(Form, Vec<Seen>)>) -> Choice {
    let dates = |seen: &[Seen]| -> BTreeSet<Date> {
        let whole = seen.iter().filter(|seen| whole(seen));
        whole.map(|seen| seen.date).collect()
    };
    let shared = tried.iter().map(|(_, seen)| dates(seen));
    let shared = shared
        .reduce(|both, more| &both & &more)
        .unwrap_or_default();
    let mut on = Vec::new();
    let tried = tried.into_iter().map(|(form, mut seen)| {
        seen.retain(|day| shared.contains(&day.date));
        on = rests_on(&seen);
        let misses = JUDGING_ENDS.map(|end| {
            let each = seen.iter().filter_map(|day| Some(day.ends[end]?.miss));
            each.sum::<f64>() / seen.len() as f64
        });
        let marks = marks(&seen);
        let edges_hold = {
            let mut edges = marks.iter().filter(|mark| is_an_edge(mark)).peekable();
            edges.peek().is_some() && edges.all(|mark| mark.passes)
        };
        Tried {
            form,
            misses,
            marks,
            edges_hold,
        }
    });
    let tried: Vec<Tried> = tried.collect();
    let added = |tried: &&Tried| tried.misses.iter().sum::<f64>();
    let held = tried.iter().filter(|tried| tried.edges_hold);
    let chosen = held.min_by(|a, b| added(a).total_cmp(&added(b)));
    Choice {
        days: shared.len(),
        rests_on: on,
        chosen: chosen.map(|tried| tried.form),
        tried,
    }
}

impl Choice {
    pub fn says_what_it_rests_on(&self) -> String {
        let years = self.rests_on.iter().map(|held| {
            let [expiry, one, more] = held.by_days_left;
            format!(
                "{} in {} ({expiry} expiry days, {one} with 1 day left, {more} with more)",
                expiry + one + more,
                held.year,
            )
        });
        let years: Vec<String> = years.collect();
        format!(
            "The form was chosen on {} days: {}.",
            self.days,
            years.join(", ")
        )
    }

    pub fn json(&self) -> Value {
        let rests_on = self.rests_on.iter().map(|held| {
            let left = LEFT.iter().zip(held.by_days_left);
            let left: BTreeMap<&str, usize> = left.map(|(name, days)| (*name, days)).collect();
            json!({"year": held.year, "days": held.by_days_left.iter().sum::<usize>(), "by_days_left": left})
        });
        let tried = self.tried.iter().map(|tried| {
            let ends = JUDGING_ENDS.map(|end| ENDS[end].0);
            json!({
                "variant": form_name(tried.form),
                "misses": [
                    {"at": ends[0], "in_usual_moves": tried.misses[0]},
                    {"at": ends[1], "in_usual_moves": tried.misses[1]},
                ],
                "added": tried.misses.iter().sum::<f64>(),
                "edges_hold": tried.edges_hold,
                "marks": tried.marks.iter().map(Mark::json).collect::<Vec<Value>>(),
            })
        });
        json!({
            "years": [CHOSEN_ON.start(), CHOSEN_ON.end()],
            "days": self.days,
            "rests_on": rests_on.collect::<Vec<Value>>(),
            "chosen": self.chosen.map(form_name),
            "variants": tried.collect::<Vec<Value>>(),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/choice.rs"]
mod tests;

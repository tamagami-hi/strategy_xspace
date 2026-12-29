use crate::whatif::behind::Form;
use crate::whatif::force::{Force, Held};
use crate::whatif::judging::{LIKE, WHOLE, form_name};
use crate::whatif::mark::Mark;
use crate::whatif::ranges::{ALL_DAYS, LEFT, marks};
use crate::whatif::seen::{ENDS, Seen};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use time::Date;

pub const CHOSEN_ON: RangeInclusive<i32> = 2020..=2022;
const JUDGING_ENDS: [usize; 2] = [1, 2];
const AS_GOOD: f64 = 1.005;

#[derive(Debug, Clone, PartialEq)]
pub struct Tried {
    pub form: Form,
    pub misses: [f64; JUDGING_ENDS.len()],
    pub marks: Vec<Mark>,
    pub edges_hold: bool,
    pub force: Option<Force>,
}

impl Tried {
    fn added(&self) -> f64 {
        self.misses.iter().sum()
    }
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
    let mut each_day = Vec::new();
    let tried = tried.into_iter().map(|(form, mut seen)| {
        seen.retain(|day| shared.contains(&day.date));
        seen.sort_by_key(|day| day.date);
        on = rests_on(&seen);
        let miss = |day: &Seen| -> f64 {
            let ends = JUDGING_ENDS.iter().filter_map(|end| day.ends[*end]);
            ends.map(|end| end.miss).sum()
        };
        each_day.push(seen.iter().map(miss).collect::<Vec<f64>>());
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
            force: None,
        }
    });
    let mut tried: Vec<Tried> = tried.collect();
    let held = |of: usize| Held {
        misses: &each_day[of],
        marks: &tried[of].marks,
        edges_hold: tried[of].edges_hold,
    };
    let forces = (1..tried.len()).map(|of| Force::of(&held(of), &held(0)));
    let forces: Vec<Option<Force>> = forces.collect();
    for (tried, force) in tried.iter_mut().skip(1).zip(forces) {
        tried.force = force;
    }
    Choice {
        days: shared.len(),
        rests_on: on,
        chosen: taken(&tried),
        tried,
    }
}

fn taken(tried: &[Tried]) -> Option<Form> {
    let passes = |tried: &&Tried| tried.force.as_ref().is_some_and(|force| force.passes);
    let taken: Vec<&Tried> = tried.iter().filter(passes).collect();
    let least = taken
        .iter()
        .min_by(|a, b| a.added().total_cmp(&b.added()))?;
    let as_good = |held: &&&Tried| held.form == LIKE && held.added() <= AS_GOOD * least.added();
    let like = taken.iter().find(as_good).filter(|_| least.form == WHOLE);
    Some(like.unwrap_or(least).form)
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

    pub fn says_what_each_does(&self) -> Vec<String> {
        let Some(first) = self.tried.first() else {
            return Vec::new();
        };
        let each = self.tried.iter().filter_map(|tried| {
            let names = [tried.form, first.form].map(form_name);
            Some(
                tried
                    .force
                    .as_ref()?
                    .said(names.each_ref().map(String::as_str)),
            )
        });
        each.collect()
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
                "added": tried.added(),
                "as_a_new_force": tried.force.as_ref().map(Force::json),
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

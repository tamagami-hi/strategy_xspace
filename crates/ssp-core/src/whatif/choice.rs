use crate::whatif::behind::Form;
use crate::whatif::judging::form_name;
use crate::whatif::mark::Mark;
use crate::whatif::ranges::{ALL_DAYS, marks};
use crate::whatif::seen::{ENDS, Seen};
use serde_json::{Value, json};
use std::collections::BTreeSet;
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
pub struct Choice {
    pub days: usize,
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

pub fn choose(tried: Vec<(Form, Vec<Seen>)>) -> Choice {
    let dates = |seen: &[Seen]| -> BTreeSet<Date> {
        let whole = seen.iter().filter(|seen| whole(seen));
        whole.map(|seen| seen.date).collect()
    };
    let shared = tried.iter().map(|(_, seen)| dates(seen));
    let shared = shared
        .reduce(|both, more| &both & &more)
        .unwrap_or_default();
    let tried = tried.into_iter().map(|(form, mut seen)| {
        seen.retain(|day| shared.contains(&day.date));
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
        chosen: chosen.map(|tried| tried.form),
        tried,
    }
}

impl Choice {
    pub fn json(&self) -> Value {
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
            "chosen": self.chosen.map(form_name),
            "variants": tried.collect::<Vec<Value>>(),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/choice.rs"]
mod tests;

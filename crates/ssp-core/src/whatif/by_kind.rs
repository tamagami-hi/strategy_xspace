use crate::whatif::luck::Stands;
use crate::whatif::mark::EDGE;
use crate::whatif::seen::{AtTheEnd, ENDS, Seen, usual_move};
use serde_json::{Map, Value, json};

pub const LEVELS: [usize; 5] = [10, 30, 50, 70, 90];
const CLOSE: usize = 2;
const A_DAY: usize = 375;
const A_QUARTER: usize = 4;
const HALF_A_DAY_S_MOVE: f64 = 0.5;
const CALM: f64 = 0.8;
const LIVELY: f64 = 1.25;
const ONE_IN: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kind {
    pub gap: f64,
    pub so_far: f64,
}

impl Kind {
    pub fn of((opened, evening): (f64, f64), vix: f64, (came, usual): (f64, f64)) -> Self {
        Self {
            gap: (opened / evening).ln() / usual_move(vix, A_DAY),
            so_far: came / usual,
        }
    }
}

type Holds = fn(&Seen) -> bool;

fn gap(day: &Seen) -> f64 {
    day.kind.map_or(f64::NAN, |kind| kind.gap)
}

fn so_far(day: &Seen) -> f64 {
    day.kind.map_or(f64::NAN, |kind| kind.so_far)
}

const KINDS: [(&str, Holds); 8] = [
    ("opened_far_below", |day| gap(day) <= -HALF_A_DAY_S_MOVE),
    ("opened_near", |day| gap(day).abs() < HALF_A_DAY_S_MOVE),
    ("opened_far_above", |day| gap(day) >= HALF_A_DAY_S_MOVE),
    ("calm_so_far", |day| so_far(day) <= CALM),
    ("usual_so_far", |day| {
        CALM < so_far(day) && so_far(day) < LIVELY
    }),
    ("lively_so_far", |day| so_far(day) >= LIVELY),
    ("expiry_day", |day| day.days_left == 0),
    ("no_expiry_day", |day| day.days_left > 0),
];

fn is_below(stands: Stands, level: usize) -> bool {
    let under = stands.under as f64 + stands.alike as f64 / 2.0;
    under * ONE_IN < (level * stands.of) as f64
}

pub fn below(stands: &[Stands]) -> [usize; LEVELS.len()] {
    LEVELS.map(|level| {
        let days = stands.iter().filter(|stands| is_below(**stands, level));
        days.count()
    })
}

fn stood(at: &[&AtTheEnd]) -> Value {
    let count = |holds: &dyn Fn(Stands) -> bool| at.iter().filter(|at| holds(at.stands)).count();
    let mean = |of: &dyn Fn(&AtTheEnd) -> f64| {
        let sum: f64 = at.iter().map(|at| of(at)).sum();
        (!at.is_empty()).then(|| sum / at.len() as f64)
    };
    json!({
        "days": at.len(),
        "below_the_lower_edge": count(&|stands| stands.is_below(EDGE)),
        "above_the_upper_edge": count(&|stands| stands.is_above(EDGE)),
        "outside_the_half": count(&|stands| !stands.is_within(A_QUARTER)),
        "miss": mean(&|at| at.miss),
        "miss_of_a_bell_at_india_vix": mean(&|at| at.rivals[0]),
    })
}

pub fn kinds_json(seen: &[Seen]) -> Value {
    let kinds = KINDS.iter().map(|(name, holds)| {
        let days = || seen.iter().filter(|day| holds(day));
        let ends = ENDS.iter().enumerate().skip(1).map(|(end, (named, _))| {
            let at: Vec<&AtTheEnd> = days().filter_map(|day| day.ends[end].as_ref()).collect();
            (named.to_string(), stood(&at))
        });
        (name.to_string(), Value::Object(ends.collect()))
    });
    Value::Object(kinds.collect())
}

fn stands_at(seen: &[Seen], end: usize) -> Vec<Stands> {
    let at = seen.iter().filter_map(|day| day.ends[end].as_ref());
    at.map(|at| at.stands).collect()
}

pub fn levels_json(seen: &[Seen]) -> Value {
    let ends = ENDS.iter().enumerate().map(|(end, (named, _))| {
        let stands = stands_at(seen, end);
        let below = LEVELS.iter().zip(below(&stands));
        let below: Map<String, Value> = below
            .map(|(level, days)| (level.to_string(), json!(days)))
            .collect();
        (
            named.to_string(),
            json!({"days": stands.len(), "below_the_paths_level": below}),
        )
    });
    Value::Object(ends.collect())
}

pub fn said_of_the_levels(seen: &[Seen]) -> Option<String> {
    let stands = stands_at(seen, CLOSE);
    let in_a_hundred = |days: usize| ONE_IN * days as f64 / stands.len() as f64;
    let shares = below(&stands).map(|days| format!("{:.0}", in_a_hundred(days)));
    let levels = LEVELS.map(|level| level.to_string());
    (!stands.is_empty()).then(|| {
        format!(
            "On {} days the close lay below the level that {} of 100 paths close below on {} in 100.",
            stands.len(),
            levels.join(", "),
            shares.join(", ")
        )
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/by_kind.rs"]
mod tests;

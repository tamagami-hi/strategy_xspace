use crate::whatif::luck::{Stands, band};
use serde_json::{Value, json};

pub const EDGE: usize = 100;
pub const FIVE_IN_100: usize = 20;
pub const EVERY_TIME: f64 = 0.99;
pub const TO_WATCH: f64 = 0.95;
const A_QUARTER: usize = 4;
const MANY_DAYS: usize = 140;
const MANY_FOR_THE_HALF: usize = 400;

type IsOutside = fn(Stands, usize) -> bool;
pub const SIDES: [(&str, IsOutside); 2] =
    [("below", Stands::is_below), ("above", Stands::is_above)];

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub mark: &'static str,
    pub what: String,
    pub group: &'static str,
    pub days: usize,
    pub found: f64,
    pub band: [f64; 2],
    pub passes: bool,
    pub word: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct Named<'a> {
    pub what: &'a str,
    pub group: &'static str,
    pub all: bool,
}

impl Mark {
    pub fn of(
        (mark, what, group): (&'static str, &str, &'static str),
        days: usize,
        (found, band): (f64, [f64; 2]),
    ) -> Self {
        Self {
            mark,
            what: what.to_string(),
            group,
            days,
            found,
            band,
            passes: band[0] <= found && found <= band[1],
            word: None,
        }
    }

    pub fn with(self, word: Option<&'static str>) -> Self {
        Self { word, ..self }
    }

    pub fn json(&self) -> Value {
        json!({
            "mark": self.mark,
            "what": self.what,
            "group": self.group,
            "days": self.days,
            "found": self.found,
            "band": self.band,
            "passes": self.passes,
            "word": self.word,
        })
    }
}

pub fn counts(shares: &[f64], level: f64) -> [f64; 2] {
    band(shares, level).map(|count| count as f64)
}

pub fn alike(days: usize, share: f64, level: f64) -> [f64; 2] {
    counts(&vec![share; days], level)
}

pub fn ranges([ninety, half]: [&'static str; 2], of: Named<'_>, stands: &[Stands]) -> Vec<Mark> {
    let days = stands.len();
    if days == 0 {
        return Vec::new();
    }
    let held = |one_in: usize| {
        let within = stands.iter().filter(|stands| stands.is_within(one_in));
        within.count() as f64
    };
    let shares = |shares: [f64; 2]| shares.map(|share| share * days as f64);
    let many = of.all || days >= MANY_DAYS;
    let allowed = match many {
        true => shares([0.85, 0.95]),
        false => alike(days, 0.9, TO_WATCH),
    };
    let first = Mark::of(
        (ninety, of.what, of.group),
        days,
        (held(FIVE_IN_100), allowed),
    );
    let mut marks = vec![first.with((!many).then_some("few_days"))];
    if of.all || days >= MANY_FOR_THE_HALF {
        let found = (held(A_QUARTER), shares([0.45, 0.55]));
        marks.push(Mark::of((half, of.what, of.group), days, found));
    }
    marks
}

pub fn edges(name: &'static str, of: Named<'_>, stands: &[Stands]) -> Vec<Mark> {
    let days = stands.len();
    if days == 0 {
        return Vec::new();
    }
    let bands = [EVERY_TIME, TO_WATCH].map(|level| alike(days, 1.0 / EDGE as f64, level));
    let each = SIDES.map(|(side, is_outside)| {
        let outside = stands.iter().filter(|stands| is_outside(**stands, EDGE));
        let outside = outside.count() as f64;
        let what = format!("{side} at {}", of.what);
        let mark = Mark::of((name, &what, of.group), days, (outside, bands[0]));
        let narrow = bands[1][0] <= outside && outside <= bands[1][1];
        let watch = (mark.passes && !narrow).then_some("to_watch");
        mark.with(watch)
    });
    each.to_vec()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/mark.rs"]
mod tests;

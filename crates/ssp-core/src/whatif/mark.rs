use crate::whatif::luck::{Stands, band};
use serde_json::{Value, json};

pub const EDGE: usize = 100;
pub const FIVE_IN_100: usize = 20;
pub const BY_LUCK: f64 = 0.999;
pub const EVERY_TIME: f64 = 0.99;
pub const MOST_TIMES: f64 = 0.95;
const TO_WATCH: &str = "to_watch";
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
    pub narrower: Option<[f64; 2]>,
    pub passes: bool,
    pub word: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct Named<'a> {
    pub what: &'a str,
    pub group: &'static str,
    pub all: bool,
}

fn is_in([low, high]: [f64; 2], found: f64) -> bool {
    low <= found && found <= high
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
            narrower: None,
            passes: is_in(band, found),
            word: None,
        }
    }

    pub fn by_luck(
        named: (&'static str, &str, &'static str),
        (days, found): (usize, f64),
        narrower: f64,
        band: impl Fn(f64) -> [f64; 2],
    ) -> Self {
        let mark = Self::of(named, days, (found, band(BY_LUCK)));
        let narrower = band(narrower);
        let is_between = mark.passes && !is_in(narrower, found);
        Self {
            narrower: Some(narrower),
            word: is_between.then_some(TO_WATCH),
            ..mark
        }
    }

    pub fn is_to_watch(&self) -> bool {
        self.word == Some(TO_WATCH)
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
            "narrower_band": self.narrower,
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
        false => alike(days, 0.9, MOST_TIMES),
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
    let band = |level: f64| alike(days, 1.0 / EDGE as f64, level);
    let each = SIDES.map(|(side, is_outside)| {
        let outside = stands.iter().filter(|stands| is_outside(**stands, EDGE));
        let found = (days, outside.count() as f64);
        let what = format!("{side} at {}", of.what);
        Mark::by_luck((name, &what, of.group), found, EVERY_TIME, band)
    });
    each.to_vec()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/mark.rs"]
mod tests;

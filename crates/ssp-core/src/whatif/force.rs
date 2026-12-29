use crate::whatif::mark::Mark;
use crate::whatif::ranges::ALL_DAYS;
use crate::whatif::redraw::{SEED, drawn, middle_90};
use serde_json::{Value, json};

const REDRAWS: usize = 2_000;
const LOWERS_BY: f64 = 0.01;
const IN_REDRAWS: f64 = 0.90;
const WORSE_AT_MOST: f64 = 0.005;
const PERCENT: f64 = 100.0;
pub const TABLES: [&str; 2] = ["B6", "hour_after"];

#[derive(Debug, Clone, PartialEq)]
pub struct Force {
    pub changes_by: f64,
    pub range: [f64; 2],
    pub lowers_in: f64,
    pub mends: Vec<&'static str>,
    pub passes: bool,
}

pub struct Held<'a> {
    pub misses: &'a [f64],
    pub marks: &'a [Mark],
    pub edges_hold: bool,
}

impl Held<'_> {
    fn holds(&self, table: &str) -> bool {
        let of = |mark: &&Mark| (mark.mark, mark.group) == (table, ALL_DAYS) && mark.days > 0;
        let mut marks = self.marks.iter().filter(of).peekable();
        marks.peek().is_some() && marks.all(|mark| mark.passes)
    }
}

impl Force {
    pub fn of(new: &Held<'_>, beside: &Held<'_>) -> Option<Self> {
        let sum = |misses: &[f64]| misses.iter().sum::<f64>();
        let mut changes = Vec::with_capacity(REDRAWS);
        drawn(new.misses.len(), REDRAWS, SEED, |counts| {
            let of = |misses: &[f64]| -> f64 {
                let each = counts.iter().zip(misses);
                each.map(|(count, miss)| f64::from(*count) * miss).sum()
            };
            changes.push(of(new.misses) / of(beside.misses) - 1.0);
        });
        let lowered = changes.iter().filter(|change| **change <= -LOWERS_BY);
        let lowers_in = lowered.count() as f64 / REDRAWS as f64;
        let mends = TABLES.into_iter();
        let mends = mends.filter(|table| new.holds(table) && !beside.holds(table));
        let mends: Vec<&'static str> = mends.collect();
        let range = middle_90(changes)?;
        let is_no_worse = !mends.is_empty() && range[1] <= WORSE_AT_MOST;
        Some(Self {
            changes_by: sum(new.misses) / sum(beside.misses) - 1.0,
            passes: new.edges_hold && (lowers_in >= IN_REDRAWS || is_no_worse),
            range,
            lowers_in,
            mends,
        })
    }

    pub fn said(&self, [name, beside]: [&str; 2]) -> String {
        let [low, high] = self.range.map(|change| change * PERCENT);
        let mends = match self.mends.as_slice() {
            [] => "no table".to_string(),
            mends => mends.join(" and "),
        };
        format!(
            "{name} beside {beside}: the miss {:+.2}% ({low:+.2} to {high:+.2}), mends {mends}: {}.",
            self.changes_by * PERCENT,
            if self.passes { "taken" } else { "not taken" },
        )
    }

    pub fn json(&self) -> Value {
        json!({
            "changes_the_miss_by": self.changes_by,
            "in_90_of_100_redraws": self.range,
            "lowers_it_by_1_in_100_in": self.lowers_in,
            "mends": self.mends,
            "passes": self.passes,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/force.rs"]
mod tests;

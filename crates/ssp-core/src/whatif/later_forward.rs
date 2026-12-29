use crate::whatif::average::Moment;
use crate::whatif::cut::Cut;
use crate::whatif::form::{After, Way};
use crate::whatif::judge::Judged;
use crate::whatif::later::{Later, LaterDay};
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::rules::Ahead;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const TOLD_AFTER: [After; 3] = [After::Sixty, After::Long, After::Close];
const LAST_TWO: [&str; 2] = ["0", "1"];

pub type Gains = BTreeMap<(After, Way), (u32, f64)>;

impl Judged {
    pub fn at_its_real_forwards(mut self) -> Self {
        self.knows_the_forwards = true;
        self
    }

    pub(super) fn ahead<'a>(&self, cut: &'a Cut, (end, to): (u64, Moment)) -> Option<Ahead<'a>> {
        if !self.knows_the_forwards || to.tau <= 0.0 {
            return Some(Ahead::new(cut, to));
        }
        let forward = self.cut(end).ok()?.forward;
        Some(Ahead::at_forward(cut, to, forward))
    }
}

pub(super) fn gains_json(days: &[&LaterDay], redraws: usize) -> Value {
    let groups = LAST_TWO
        .into_iter()
        .chain(Later::ALL.map(Later::name))
        .enumerate();
    let mut rows = Vec::new();
    for (left, name) in groups {
        let is_its = |day: &&&LaterDay| match day.errors.days_left {
            few if few < LAST_TWO.len() => few == left,
            more => Later::of(more).map(Later::name) == Some(name),
        };
        for after in TOLD_AFTER {
            for way in Way::ALL {
                let of = |day: &&LaterDay| {
                    let (starts, points) = day.gains.get(&(after, way))?;
                    Some(points / f64::from(*starts))
                };
                let held: Vec<f64> = days.iter().filter(is_its).filter_map(of).collect();
                if held.is_empty() {
                    continue;
                }
                let mut again = Vec::new();
                drawn(held.len(), redraws, SEED, |counts| {
                    let taken = held.iter().zip(counts);
                    let taken = taken.map(|(points, count)| points * f64::from(*count));
                    again.push(taken.sum::<f64>() / held.len() as f64);
                });
                rows.push(json!({
                    "days_left": name,
                    "after": after.name(),
                    "way": way.name(),
                    "days": held.len(),
                    "points": held.iter().sum::<f64>() / held.len() as f64,
                    "range": middle_90(again),
                }));
            }
        }
    }
    Value::Array(rows)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/later_forward.rs"]
mod tests;

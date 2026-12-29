use crate::sweep::seeded::SplitMix64;
use crate::whatif::own_part::{Among, MIDDLE, OwnPartSeen};
use crate::whatif::priced_seen::LEFT;
use serde_json::{Map, Value, json};

pub const THIRDS: [&str; 3] = ["calm", "usual", "lively"];
pub const TOLD_BY: [(&str, usize); 2] = [
    ("by_the_clock_of_today", 0),
    ("by_the_clock_of_the_lender_s_own_day", 2),
];
const CALM: usize = 0;
const LIVELY: usize = THIRDS.len() - 1;
const AFTER_AN_HOUR: usize = 0;
const REDRAWS: usize = 2_000;
const ENOUGH: f64 = 0.95;
const SEED: u64 = 0x5E34_2026_1229;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Day {
    lively: f64,
    real: f64,
    lent: f64,
}

type Distance = fn(&Day) -> f64;
const DISTANCES: [(&str, Distance); 2] = [
    ("the_real_own_part", |day| day.real),
    ("the_lent_ones", |day| day.lent),
];

pub fn at_the_shares<const N: usize>(mut values: Vec<(f64, f64)>, shares: [f64; N]) -> [f64; N] {
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let whole: f64 = values.iter().map(|(_, weight)| weight).sum();
    shares.map(|share| {
        let mut so_far = 0.0;
        let reaches = values.iter().find(|(_, weight)| {
            so_far += weight;
            so_far >= share * whole
        });
        let last = values.last().map(|(value, _)| *value);
        reaches
            .map(|(value, _)| *value)
            .or(last)
            .unwrap_or(f64::NAN)
    })
}

fn thirds(seen: &[OwnPartSeen], told_by: usize) -> [Vec<Day>; THIRDS.len()] {
    let mut thirds: [Vec<Day>; THIRDS.len()] = Default::default();
    for left in 0..LEFT.len() {
        let of = |day: &OwnPartSeen| {
            let among: Among = day.ends[AFTER_AN_HOUR].as_ref()?.lent[told_by]?;
            Some(Day {
                lively: day.lively,
                real: (among.real - among.at[MIDDLE]).abs(),
                lent: among.apart,
            })
        };
        let days = seen.iter().filter(|day| day.days_left == left);
        let mut days: Vec<Day> = days.filter_map(of).collect();
        days.sort_by(|a, b| a.lively.total_cmp(&b.lively));
        let count = days.len();
        for (rank, day) in days.into_iter().enumerate() {
            thirds[rank * THIRDS.len() / count].push(day);
        }
    }
    thirds
}

fn middle(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied()
}

fn redrawn(days: &[Day], of: Distance, dice: &mut SplitMix64) -> Option<f64> {
    let drawn = (0..days.len()).map(|_| of(&days[dice.below(days.len() as u64) as usize]));
    middle(drawn.collect())
}

fn larger_on_lively_days(thirds: &[Vec<Day>; THIRDS.len()], of: Distance) -> Option<[f64; 2]> {
    let of_all = |third: usize| middle(thirds[third].iter().map(of).collect());
    let ratio = of_all(LIVELY)? / of_all(CALM)?;
    let mut dice = SplitMix64::new(SEED);
    let mut larger = 0;
    for _ in 0..REDRAWS {
        let [lively, calm] = [LIVELY, CALM].map(|third| redrawn(&thirds[third], of, &mut dice));
        larger += usize::from(lively? > calm?);
    }
    Some([ratio, larger as f64 / REDRAWS as f64])
}

pub fn spells_json(seen: &[OwnPartSeen]) -> Value {
    let told = TOLD_BY.map(|(name, told_by)| {
        let thirds = thirds(seen, told_by);
        let found = DISTANCES.map(|(_, of)| larger_on_lively_days(&thirds, of));
        let [real, lent] = found.map(|found| found.map(|[_, share]| share >= ENOUGH));
        let each = THIRDS.iter().zip(&thirds).map(|(name, days)| {
            let at = |of: Distance| middle(days.iter().map(of).collect());
            let told = json!({
                "days": days.len(),
                "expected_size_over_india_vix": at(|day| day.lively),
                "middle_distance": DISTANCES.iter().map(|(name, of)| {
                    ((*name).to_string(), json!(at(*of)))
                }).collect::<Map<String, Value>>(),
            });
            ((*name).to_string(), told)
        });
        let larger = DISTANCES.iter().zip(found).map(|((name, _), found)| {
            let told = json!({
                "lively_over_calm": found.map(|[ratio, _]| ratio),
                "above_one_in_so_many_redraws": found.map(|[_, share]| share),
            });
            ((*name).to_string(), told)
        });
        let told = json!({
            "thirds": each.collect::<Map<String, Value>>(),
            "larger_on_lively_days": larger.collect::<Map<String, Value>>(),
            "worth_a_mark": real.zip(lent).map(|(real, lent)| real && !lent),
        });
        (name.to_string(), told)
    });
    Value::Object(told.into_iter().collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/own_part_spells.rs"]
mod tests;
